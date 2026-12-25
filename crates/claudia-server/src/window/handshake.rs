//! The hello (protocol 4, part 3b): the window's first frame, read and checked, and why one is refused. The password is
//! ignored in the cut: every window of this device is its author's (credentials come with the cryptography, M9).

use claudia_protocol::command_event::RequestId;
use claudia_protocol::errors::{ErrorCode, ProtocolError};
use claudia_protocol::handshake::{Hello, PROTOCOL};
use serde_json::Value;

use super::close::Close;
use super::dispatch::error;
use super::frames;
use crate::Error;
use crate::host::NewDocumentNames;

/// The most characters a name given as a document is created may have (D3097).
const LONGEST_NAME: usize = 200;

/// A hello refused: the answer to it, and how the window closes then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct HelloRefused {
    /// The id of the hello, if it had one.
    pub(super) id: Option<RequestId>,
    /// Why.
    pub(super) refused: ProtocolError,
    /// The close that follows the answer.
    pub(super) close: Close,
}

impl HelloRefused {
    fn bad(id: Option<RequestId>, message: impl Into<String>) -> Self {
        Self {
            id,
            refused: error(ErrorCode::BadRequest, message),
            close: Close::BadHello,
        }
    }
}

/// Reads the first frame, `text`, as a hello: the request's id and the hello. A version other than protocol 4 is
/// refused before the rest is read, as protocol 3 did (D2162), so that a client of another version is told so.
pub(super) fn read(text: &str) -> Result<(RequestId, Hello), HelloRefused> {
    let request = frames::read(text).map_err(|malformed| HelloRefused::bad(malformed.id, malformed.reason))?;
    let id = Some(request.id.clone());
    if request.method != "hello" {
        return Err(HelloRefused::bad(id, "the first message must be hello"));
    }
    if !request.params.is_object() {
        return Err(HelloRefused::bad(id, "a hello's parameters are an object"));
    }
    match request.params.get("protocol") {
        Some(Value::Number(version)) if version.as_u64() == Some(u64::from(PROTOCOL)) => {}
        Some(Value::Number(_) | Value::Null) | None => {
            return Err(HelloRefused {
                id,
                refused: error(
                    ErrorCode::UnsupportedProtocol,
                    format!("this device speaks protocol {PROTOCOL}; reload the page"),
                ),
                close: Close::OtherProtocol,
            });
        }
        Some(_) => return Err(HelloRefused::bad(id, "the protocol is a number")),
    }
    let hello = serde_json::from_value(request.params).map_err(|error| HelloRefused::bad(id, error.to_string()))?;
    Ok((request.id, hello))
}

/// The names `hello`, the request `id`, gives the document it creates, without the white space around them.
pub(super) fn new_document_names(id: &RequestId, hello: &Hello) -> Result<NewDocumentNames, HelloRefused> {
    let named = |what: &str, name: &str| {
        let name = name.trim();
        if name.chars().count() > LONGEST_NAME {
            let message = format!("{what} is longer than {LONGEST_NAME} characters");
            return Err(HelloRefused::bad(Some(id.clone()), message));
        }
        Ok(name.to_owned())
    };
    Ok(NewDocumentNames {
        document: named("the document's name", hello.name.as_deref().unwrap_or_default())?,
        author: named("the user's name", &hello.user.0)?,
    })
}

/// The hello `id` refused because its document could not be opened, as `failed` says.
pub(super) fn not_opened(id: RequestId, failed: &Error) -> HelloRefused {
    let (code, close) = match failed {
        Error::NotADocumentId => (ErrorCode::BadRequest, Close::BadHello),
        Error::NoSuchDocument => (ErrorCode::NotFound, Close::NotFound),
        Error::DocumentHostEnded | Error::FileChanging | Error::SeveralFiles => {
            (ErrorCode::Restarted, Close::Restarted)
        }
        Error::Stopping => (ErrorCode::Unavailable, Close::GoingAway),
        // A failed store or a document that cannot be opened: closed until the program restarts (D3093). Whatever
        // else could fail as a document is created or opened is the same to the window.
        _ => (ErrorCode::Held, Close::Held),
    };
    // Only words that name no file (coding standards §6): an error of the file system or the store may name its path.
    let message = match failed {
        Error::NotADocumentId
        | Error::NoSuchDocument
        | Error::DocumentHostEnded
        | Error::FileChanging
        | Error::SeveralFiles
        | Error::Stopping
        | Error::StoreFailed => failed.to_string(),
        _ => close.reason().to_owned(),
    };
    HelloRefused {
        id: Some(id),
        refused: error(code, message),
        close,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hello_of_protocol_4_is_read_whatever_its_password() {
        let (id, hello) =
            read(r#"{"id": 1, "method": "hello", "params": {"protocol": 4, "user": "x", "password": ""}}"#).unwrap();
        assert_eq!(id, RequestId::Number(1));
        assert_eq!(hello.create, None);
    }

    #[test]
    fn a_hello_of_another_or_no_version_is_refused_before_the_rest_is_read() {
        for params in [
            r#"{"protocol": 3}"#,
            r#"{"protocol": 5, "user": 1}"#,
            "{}",
            r#"{"protocol": null}"#,
        ] {
            let frame = format!(r#"{{"id": 1, "method": "hello", "params": {params}}}"#);
            let refused = read(&frame).unwrap_err();
            assert_eq!(refused.refused.code, ErrorCode::UnsupportedProtocol, "{params}");
            assert_eq!(refused.close, Close::OtherProtocol, "{params}");
        }
    }

    #[test]
    fn a_hello_whose_version_is_no_number_or_that_misses_a_field_is_a_bad_request() {
        for params in [r#"{"protocol": "4"}"#, r#"{"protocol": 4}"#, "[4]", r#""protocol""#] {
            let frame = format!(r#"{{"id": 1, "method": "hello", "params": {params}}}"#);
            let refused = read(&frame).unwrap_err();
            assert_eq!(refused.refused.code, ErrorCode::BadRequest, "{params}");
            assert_eq!(refused.close, Close::BadHello, "{params}");
        }
    }

    #[test]
    fn a_document_not_opened_says_why_and_closes_as_protocol_3_did() {
        let id = RequestId::Number(1);
        let cases = [
            (Error::NotADocumentId, ErrorCode::BadRequest, Close::BadHello),
            (Error::NoSuchDocument, ErrorCode::NotFound, Close::NotFound),
            (Error::DocumentHostEnded, ErrorCode::Restarted, Close::Restarted),
            (Error::FileChanging, ErrorCode::Restarted, Close::Restarted),
            (Error::SeveralFiles, ErrorCode::Restarted, Close::Restarted),
            (Error::Stopping, ErrorCode::Unavailable, Close::GoingAway),
            (Error::StoreFailed, ErrorCode::Held, Close::Held),
            (Error::OtherDocument, ErrorCode::Held, Close::Held),
        ];
        for (error, code, close) in cases {
            let refused = not_opened(id.clone(), &error);
            assert_eq!((refused.refused.code, refused.close), (code, close), "{error}");
            // Words naming no file: the error's own for those whose words name none, the close's for the rest.
            let words = if matches!(error, Error::OtherDocument) {
                close.reason().to_owned()
            } else {
                error.to_string()
            };
            assert_eq!(refused.refused.message, words, "{error}");
        }
    }
}

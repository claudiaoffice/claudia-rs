//! The error of an answer that failed (D3005, D3012): `{"id": 7, "ok": false, "error": {"code", "message", ...}}`.
//! The codes are protocol 3's, but `stale` (D3010, D3012), and `not_in_this_build` (D3128).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ids::User;

/// Why a request failed: what a client acts on, apart from the message, which is for people.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// A malformed message, an unknown or missing parameter, a wrong type, or a limit passed.
    BadRequest,
    /// No such method in protocol 4.
    UnknownMethod,
    /// A method of protocol 4 that this build of the core does not serve yet (D3128).
    NotInThisBuild,
    /// Understood but refused; nothing changed.
    CommandError,
    /// The person may not do this.
    Forbidden,
    /// Missing or wrong credentials.
    Unauthorized,
    /// Somebody else has opened the document on this device since the core started: `signed_in` says who (D3188).
    SignedInAsAnother,
    /// The password chosen is too easy to guess: it needs at least 8 characters, with a capital letter, a small letter and a
    /// digit.
    WeakPassword,
    /// The name and the one-time code are nobody's (D3195).
    CodeWrong,
    /// Somebody came in with the one-time code already.
    CodeUsed,
    /// A newer one-time code took the place of this one.
    CodeReplaced,
    /// Somebody is called so in the document, or invited under that name.
    NameTaken,
    /// An older version of the core made the document, which this one can't open.
    MadeByOlderVersion,
    /// The document is of a kind this version of the core doesn't know: a newer one can open it (D3277).
    MadeByNewerVersion,
    /// What a hello with `import` names is not held any more: nothing was made, and the file can be sent again (D3255).
    ImportGone,
    /// The file of an export could not be made: nothing is held, and the window can ask again (D3256).
    ExportFailed,
    /// To an export the window gave up before its file was made: it cancelled, or asked for another.
    ExportCancelled,
    /// To `set_page`: a side of the paper is shorter than 25 mm or longer than 1200 mm. The page stays as it was (D3288).
    PaperSize,
    /// To `set_page`: the margins leave less than 10 mm for what is on the page, as it lies or turned. The page stays as it
    /// was (D3288).
    NoRoom,
    /// No such document, or a character not here, such as a provisional id the core cannot resolve (D3120).
    NotFound,
    /// A limit of the core was reached.
    Unavailable,
    /// The document is stored but nobody who holds its keys has opened it yet.
    Sealed,
    /// Somebody else holds that part of the document now; nothing changed (D3012, D3120).
    Locked,
    /// This edit waits for new keys, which an owner's or editor's claudia gives: somebody who is out has all there are (D3276). Nothing changed.
    WaitsForKeys,
    /// It would overwrite a colleague's later work; nothing changed.
    Conflict,
    /// A login came too soon after failed ones: `retry_after` says how long to wait.
    TooManyTries,
    /// More of this than is allowed in a minute; nothing was done.
    TooMany,
    /// An error of the core: the request may or may not have been applied.
    Internal,
    /// The core cannot take this now; nothing was done.
    Busy,
    /// The hello named a version of the protocol the core does not speak (D3006).
    UnsupportedProtocol,
    /// The document could not be saved: this edit did not happen, and the document closes (D3093).
    NotSaved,
    /// The document's host ended as the person came in; connect again.
    Restarted,
    /// The document is held closed until somebody opens it again.
    Held,
}

/// The error of an answer that failed. It may carry more than its code and message: a client reads what it knows and
/// passes over the rest (D3005).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ProtocolError {
    /// Why.
    pub code: ErrorCode,
    /// What happened, for people.
    pub message: String,
    /// With `locked`: who holds the part, when their name is known here: this device's author for their own other
    /// window, else the name another device's presence gives (D3177).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_by: Option<User>,
    /// With `locked`: whether the part is held in another window of this device, by its author (D3177): a client tells
    /// "you, in another window" by this alone, never by `held_by` being left out, as for `held` and `previews`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_window: Option<bool>,
    /// With `signed_in_as_another`: who has opened the document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_in: Option<User>,
    /// With `too_many_tries`: the whole seconds to wait.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after: Option<u32>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_code_is_its_name_in_snake_case_and_stale_is_gone() {
        assert_eq!(
            serde_json::to_value(ErrorCode::NotInThisBuild).unwrap(),
            json!("not_in_this_build")
        );
        assert_eq!(serde_json::to_value(ErrorCode::NotFound).unwrap(), json!("not_found"));
        assert!(serde_json::from_value::<ErrorCode>(json!("stale")).is_err());
    }

    #[test]
    fn a_locked_error_names_who_holds_and_reads_fields_it_does_not_know() {
        let error = ProtocolError {
            code: ErrorCode::Locked,
            message: "Ana is typing here".to_owned(),
            held_by: Some(User("Ana".to_owned())),
            own_window: Some(false),
            signed_in: None,
            retry_after: None,
        };
        let wire = json!({"code": "locked", "message": "Ana is typing here", "held_by": "Ana", "own_window": false});
        assert_eq!(serde_json::to_value(&error).unwrap(), wire);
        let later = json!({"code": "locked", "message": "m", "held_by": "Ana", "region": {}});
        assert_eq!(
            serde_json::from_value::<ProtocolError>(later).unwrap().code,
            ErrorCode::Locked
        );
    }
}

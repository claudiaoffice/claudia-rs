//! Protocol 4's framing (D3005), kept as protocol 3's: a request `{id, method, params}`, its one answer
//! `{id, ok: true, result}` or `{id, ok: false, error}`, and an event `{event, data}`. Private to `window`: the shapes
//! inside them are `claudia-protocol`'s.

use claudia_protocol::command_event::RequestId;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// A request a window sent.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Request {
    /// Its id, echoed in its answer and as the `cause` of the events it caused (D3011).
    pub(super) id: RequestId,
    /// The method.
    pub(super) method: String,
    /// Its parameters, read by the method; `{}` when the frame gives none.
    pub(super) params: Value,
}

/// A frame that is no request: what is wrong, and its id if one could be read.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Malformed {
    /// The id, if the frame had one.
    pub(super) id: Option<RequestId>,
    /// What is wrong.
    pub(super) reason: String,
}

/// A request as it travels.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireRequest {
    id: RequestId,
    method: String,
    #[serde(default)]
    params: Option<Value>,
}

/// Reads the text frame `text` as a request.
pub(super) fn read(text: &str) -> Result<Request, Malformed> {
    let value: Value = serde_json::from_str(text).map_err(|error| Malformed {
        id: None,
        reason: format!("not JSON: {error}"),
    })?;
    let id = value
        .get("id")
        .and_then(|id| serde_json::from_value::<RequestId>(id.clone()).ok());
    let request: WireRequest = serde_json::from_value(value).map_err(|error| Malformed {
        id: id.clone(),
        reason: format!("not a request: {error}"),
    })?;
    Ok(Request {
        id: request.id,
        method: request.method,
        params: request.params.unwrap_or_else(|| json!({})),
    })
}

/// The answer to the request `id`: its result.
pub(super) fn answer(id: &RequestId, result: &impl Serialize) -> String {
    json!({"id": id, "ok": true, "result": result}).to_string()
}

/// The answer to the request `id`, or to a frame with no id, refusing it with `error`.
pub(super) fn refusal(id: Option<&RequestId>, error: &impl Serialize) -> String {
    json!({"id": id, "ok": false, "error": error}).to_string()
}

/// The event `event`, carrying `data`.
pub(super) fn event(event: &str, data: &impl Serialize) -> String {
    json!({"event": event, "data": data}).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_without_params_takes_none() {
        let request = read(r#"{"id": 7, "method": "ping"}"#).unwrap();
        assert_eq!(request.id, RequestId::Number(7));
        assert_eq!(request.method, "ping");
        assert_eq!(request.params, json!({}));
    }

    #[test]
    fn a_frame_that_is_no_request_keeps_the_id_it_has() {
        let malformed = read(r#"{"id": "a", "params": {}}"#).unwrap_err();
        assert_eq!(malformed.id, Some(RequestId::Text("a".to_owned())));
        assert!(malformed.reason.contains("method"), "{}", malformed.reason);
        assert_eq!(read("not json").unwrap_err().id, None);
        assert!(read(r#"{"id": 1, "method": "ping", "extra": 1}"#).is_err());
    }

    #[test]
    fn an_answer_and_a_refusal_echo_the_id_and_say_ok() {
        let id = RequestId::Number(3);
        assert_eq!(
            serde_json::from_str::<Value>(&answer(&id, &json!({}))).unwrap(),
            json!({"id": 3, "ok": true, "result": {}})
        );
        assert_eq!(
            serde_json::from_str::<Value>(&refusal(None, &json!({"code": "bad_request"}))).unwrap(),
            json!({"id": null, "ok": false, "error": {"code": "bad_request"}})
        );
        assert_eq!(
            serde_json::from_str::<Value>(&event("named", &json!({}))).unwrap(),
            json!({"event": "named", "data": {}})
        );
    }
}

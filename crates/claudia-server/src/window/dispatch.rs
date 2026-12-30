//! Dispatch (Taiga #1042): each request of a window, by hand for the few methods of the first P2P cut; every other
//! method of protocol 4 refused as not in this build, so that the web can tell a missing feature from a broken one, and
//! a name protocol 4 does not have as an unknown method. And the document host's events, turned into protocol 4's.

use axum::extract::ws::{Message, WebSocket};
use claudia_core::storage::Store;
use claudia_protocol::command_event::RequestId;
use claudia_protocol::empty::Empty;
use claudia_protocol::errors::{ErrorCode, ProtocolError};
use claudia_protocol::session_events::OutEvent;
use claudia_protocol::table::METHODS;
use serde_json::Value;

use super::exporting::{Answered, WindowExport};
use super::frames::Request;
use super::methods::Answer;
use super::{frames, history_to_protocol, host_to_protocol, methods, page_methods, people_methods};
use crate::documents::Documents;
use crate::host::{AttachedWindow, WindowEvent};

/// The window's `WebSocket` failed or was closed: the window task ends.
#[derive(Debug)]
pub(super) struct Gone;

/// A refusal with `code`, saying `message`.
pub(super) fn error(code: ErrorCode, message: impl Into<String>) -> ProtocolError {
    ProtocolError {
        code,
        message: message.into(),
        held_by: None,
        own_window: None,
        signed_in: None,
        retry_after: None,
    }
}

/// Serves what came from the window: a request in a text frame, or anything else; [`Gone`] once the window closed or
/// its `WebSocket` failed, when nobody is left to tell.
pub(super) async fn message<S: Store + Send + 'static>(
    socket: &mut WebSocket,
    window: &mut AttachedWindow,
    export: &mut WindowExport,
    documents: &Documents<S>,
    message: Option<Result<Message, axum::Error>>,
) -> Result<(), Gone>
where
    S::Error: Send + Sync + 'static,
{
    match message {
        Some(Ok(Message::Text(frame))) => request(socket, window, export, documents, frame.as_str()).await,
        Some(Ok(Message::Binary(_))) => {
            let refused = error(ErrorCode::BadRequest, "protocol 4 sends text frames only");
            send(socket, frames::refusal(None, &refused)).await
        }
        Some(Ok(Message::Ping(_) | Message::Pong(_))) => Ok(()),
        Some(Ok(Message::Close(_)) | Err(_)) | None => Err(Gone),
    }
}

/// Serves the request in the text frame `frame` of `window`, and sends its answer, after the events it caused.
async fn request<S: Store + Send + 'static>(
    socket: &mut WebSocket,
    window: &mut AttachedWindow,
    export: &mut WindowExport,
    documents: &Documents<S>,
    frame: &str,
) -> Result<(), Gone>
where
    S::Error: Send + Sync + 'static,
{
    let request = match frames::read(frame) {
        Ok(request) => request,
        Err(malformed) => {
            let refused = error(ErrorCode::BadRequest, malformed.reason);
            return send(socket, frames::refusal(malformed.id.as_ref(), &refused)).await;
        }
    };
    let id = request.id.clone();
    match method(socket, window, export, documents, request).await? {
        Some(answer) => answered(socket, (id, answer)).await,
        None => Ok(()),
    }
}

/// Serves `request` of `window`: its answer, or none for an export, which is answered once its file
/// is made.
async fn method<S: Store + Send + 'static>(
    socket: &mut WebSocket,
    window: &mut AttachedWindow,
    export: &mut WindowExport,
    documents: &Documents<S>,
    Request { id, method, params }: Request,
) -> Result<Option<Answer>, Gone>
where
    S::Error: Send + Sync + 'static,
{
    let answer = match method.as_str() {
        "export_office" => {
            let given_up = export.start(window, id, params);
            for given_up in given_up {
                answered(socket, given_up).await?;
            }
            return Ok(None);
        }
        "cancel_export" => {
            if let Some(given_up) = export.cancel() {
                answered(socket, given_up).await?;
            }
            methods::result(&Empty {})
        }
        method => at_once(socket, window, documents, &id, method, params).await?,
    };
    Ok(Some(answer))
}

/// Serves the request `id` of `window` for `method`, one that is answered before the next request is read.
async fn at_once<S: Store + Send + 'static>(
    socket: &mut WebSocket,
    window: &mut AttachedWindow,
    documents: &Documents<S>,
    id: &RequestId,
    method: &str,
    params: Value,
) -> Result<Answer, Gone>
where
    S::Error: Send + Sync + 'static,
{
    Ok(match method {
        "ping" => methods::ping(socket, window).await?,
        "replace_text" => methods::replace_text(socket, window, id, params).await?,
        "look" => methods::look(socket, window, params).await?,
        "presence" => methods::presence(window, params),
        "paragraphs" => methods::paragraphs(socket, window).await?,
        "snapshot" => methods::snapshot(socket, window).await?,
        "page" => page_methods::page(socket, window).await?,
        "set_page" => page_methods::set_page(socket, window, id, params).await?,
        "log" => methods::log(socket, window, params).await?,
        "branches" => methods::branches(socket, window).await?,
        "roster" => people_methods::roster(socket, window).await?,
        "add_user" => people_methods::add_user(socket, window, documents, params).await?,
        "new_code" => people_methods::new_code(socket, window, documents, params).await?,
        other => Err(refusal(other)),
    })
}

/// Sends the window the answer of one of its requests.
pub(super) async fn answered(socket: &mut WebSocket, (id, answer): Answered) -> Result<(), Gone> {
    let frame = match answer {
        Ok(result) => frames::answer(&id, &result),
        Err(refused) => frames::refusal(Some(&id), &refused),
    };
    send(socket, frame).await
}

/// Waits for `answer` of `window`'s document host, sending the window its events meanwhile, and every event waiting
/// once it comes: those the request caused came before its answer (D3005).
pub(super) async fn awaiting<T>(
    socket: &mut WebSocket,
    window: &mut AttachedWindow,
    answer: impl Future<Output = T>,
) -> Result<T, Gone> {
    let author = window.author_name();
    let mut answer = std::pin::pin!(answer);
    loop {
        tokio::select! {
            biased;
            event = window.next_event() => match event {
                Some(event) => self::event(socket, &author, event).await?,
                // The window is let go: nothing is answered for it any more, and it then sees its events end.
                None => return Ok(answer.await),
            },
            done = &mut answer => {
                while let Some(event) = window.event_now() {
                    self::event(socket, &author, event).await?;
                }
                return Ok(done);
            }
        }
    }
}

/// Sends `event` to the window as protocol 4 says it, the device's author named `author` (D3107).
pub(super) async fn event(socket: &mut WebSocket, author: &str, event: WindowEvent) -> Result<(), Gone> {
    for frame in event_frames(event, author) {
        send(socket, frame).await?;
    }
    Ok(())
}

/// `event` as the frames of protocol 4's events: one, but for the lines of the history, each of which has its own.
fn event_frames(event: WindowEvent, author: &str) -> Vec<String> {
    let frame = match event {
        WindowEvent::StepsListed {
            cause,
            version_vector,
            lines,
        } => {
            return lines
                .into_iter()
                .map(|line| history_to_protocol::command_event(line, &version_vector, cause.as_ref()))
                .map(|command| frames::event("command", &command))
                .collect();
        }
        WindowEvent::Text { cause, operations } => {
            frames::event("text", &host_to_protocol::text_event_batch(cause.as_ref(), &operations))
        }
        WindowEvent::Page(page) => frames::event("page", &page_methods::page_event(&page)),
        WindowEvent::Named { session, names } => {
            frames::event("named", &host_to_protocol::named_event(session, &names))
        }
        WindowEvent::Connected { connected, apart } => {
            frames::event("connected", &host_to_protocol::connected_event(connected, apart))
        }
        WindowEvent::Waiting { step } => frames::event("waiting", &host_to_protocol::waiting_event(step)),
        WindowEvent::Released { step } => frames::event("released", &host_to_protocol::released_event(step)),
        WindowEvent::People(places) => frames::event("people", &host_to_protocol::people_event(&places, author)),
        WindowEvent::Held(held) => frames::event("held", &host_to_protocol::held_event(&held, author)),
        WindowEvent::Joined(person) => frames::event("joined", &host_to_protocol::peer_person(&person)),
        WindowEvent::Left(person) => frames::event("left", &host_to_protocol::left_event(&person)),
        WindowEvent::OtherWaited { step, author_name } => frames::event(
            "other_waited",
            &host_to_protocol::other_waited_event(step, author_name.as_deref()),
        ),
        WindowEvent::Previews(previews) => {
            frames::event("previews", &host_to_protocol::previews_event(&previews, author))
        }
        WindowEvent::PeopleListed => frames::event("roster_changed", &Empty {}),
        WindowEvent::Out(why) => frames::event(
            "out",
            &OutEvent {
                why: people_methods::why_out(why),
            },
        ),
        WindowEvent::OtherWroteApart(other) => {
            frames::event("offline_branch", &host_to_protocol::offline_branch_event(&other))
        }
    };
    vec![frame]
}

/// Why a method this build does not serve is refused: `hello` once welcomed, a method of protocol 4 not in the cut,
/// or a name protocol 4 does not have.
fn refusal(method: &str) -> ProtocolError {
    if method == "hello" {
        error(ErrorCode::BadRequest, "the window has said hello already")
    } else if METHODS.iter().any(|known| known.name == method) {
        error(
            ErrorCode::NotInThisBuild,
            format!("{method} is not in this build of claudia"),
        )
    } else {
        error(ErrorCode::UnknownMethod, format!("protocol 4 has no method {method}"))
    }
}

/// Sends the text frame `frame`, within the time a window has to read it.
async fn send(socket: &mut WebSocket, frame: String) -> Result<(), Gone> {
    super::send(socket, frame).await
}

#[cfg(test)]
mod tests {
    use claudia_core::replication::{Dot, OpeningId};
    use serde_json::json;

    use crate::host::{PreviewId, TypingPreview, Typist};

    use super::*;

    fn frame(event: WindowEvent) -> Value {
        serde_json::from_str(&event_frames(event, "Ana").concat()).unwrap_or_default()
    }

    #[test]
    fn the_events_no_document_host_sends_yet_each_have_their_protocol_4_name() {
        let step = Dot {
            opening: OpeningId::from_random(0x4d),
            counter: 2,
        };
        let connected = frame(WindowEvent::Connected {
            connected: true,
            apart: false,
        });
        assert_eq!(
            connected,
            json!({"event": "connected", "data": {"connected": true, "apart": false}})
        );
        assert_eq!(frame(WindowEvent::Waiting { step })["event"], json!("waiting"));
        let released = frame(WindowEvent::Released { step });
        assert_eq!(
            (released["event"].clone(), released["data"]["step"].clone()),
            (json!("released"), json!(host_to_protocol::dot_id(step)))
        );
        assert_eq!(
            frame(WindowEvent::Held(Vec::new())),
            json!({"event": "held", "data": {"items": []}})
        );
        assert_eq!(
            frame(WindowEvent::People(Vec::new())),
            json!({"event": "people", "data": {"items": []}})
        );
        let ben = crate::host::PeerPerson {
            id: 7,
            name: "Ben".to_owned(),
            colour: "#1f77b4".to_owned(),
        };
        let joined = frame(WindowEvent::Joined(ben.clone()));
        assert_eq!(joined["event"], json!("joined"));
        assert_eq!(joined["data"], json!({"id": 7, "user": "Ben", "color": "#1f77b4"}));
        let left = frame(WindowEvent::Left(ben));
        assert_eq!(left, json!({"event": "left", "data": {"id": 7, "user": "Ben"}}));
        let waited = frame(WindowEvent::OtherWaited {
            step,
            author_name: Some("Ben".to_owned()),
        });
        assert_eq!(
            (waited["event"].clone(), waited["data"]["user"].clone()),
            (json!("other_waited"), json!("Ben"))
        );
        let apart = frame(WindowEvent::OtherWroteApart(crate::host::OtherWrote {
            branch: step,
            author_name: Some("Ben".to_owned()),
            on_main: false,
            together: false,
        }));
        assert_eq!(apart["event"], json!("offline_branch"));
        assert_eq!(apart["data"]["branch"]["label"], json!("Ben"));
    }

    #[test]
    fn who_is_out_is_told_why() {
        use claudia_core::people::WhyOut;
        for (why, named) in [
            (WhyOut::UsedTwice, "code_used_twice"),
            (WhyOut::TakenByAnother, "code_used_by_another"),
            (WhyOut::Replaced, "code_replaced"),
        ] {
            assert_eq!(
                frame(WindowEvent::Out(why)),
                json!({"event": "out", "data": {"why": named}})
            );
        }
        assert_eq!(
            frame(WindowEvent::PeopleListed),
            json!({"event": "roster_changed", "data": {}})
        );
    }

    #[test]
    fn previews_go_as_one_set_named_by_the_session_and_typed_by_the_author_in_another_window() {
        let opening = OpeningId::from_random(0x4d);
        let dot = |counter| Dot { opening, counter };
        let preview = TypingPreview {
            id: PreviewId::Session(3),
            typist: Typist::OwnWindow,
            after: None,
            char_range: Some((dot(2), dot(5))),
            text: "Thüs".to_owned(),
            caret: 3,
        };
        let empty = TypingPreview {
            char_range: None,
            after: Some(dot(1)),
            ..preview.clone()
        };
        let series = "0000000000000000000000000000004d";
        assert_eq!(
            frame(WindowEvent::Previews(vec![preview, empty])),
            json!({"event": "previews", "data": {"items": [
                {"id": "~3", "user": "Ana", "own_window": true, "after": null,
                 "char_range": {"from": [series, 2], "to": [series, 5]}, "text": "Thüs", "caret": 3},
                {"id": "~3", "user": "Ana", "own_window": true, "after": [series, 1], "char_range": null, "text": "Thüs", "caret": 3},
            ]}})
        );
        assert_eq!(
            frame(WindowEvent::Previews(Vec::new())),
            json!({"event": "previews", "data": {"items": []}})
        );
    }
}

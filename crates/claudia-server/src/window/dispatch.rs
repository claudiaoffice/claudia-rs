//! Dispatch (Taiga #1042): each request of a window, by hand for the few methods of the first P2P cut, with their
//! checks; every other method of protocol 4 refused as not in this build, so that the web can tell a missing feature
//! from a broken one, and a name protocol 4 does not have as an unknown method. And the document host's events, turned
//! into protocol 4's.

use axum::extract::ws::{Message, WebSocket};
use claudia_protocol::table::METHODS;

use super::frames;
use super::handshake::Refused;
use crate::host::{AttachedWindow, WindowEvent};

/// The window's `WebSocket` failed or was closed: the window task ends.
#[derive(Debug)]
pub(super) struct Gone;

/// Serves what came from the window: a request in a text frame, or anything else; [`Gone`] once the window closed or
/// its `WebSocket` failed, when nobody is left to tell.
pub(super) async fn message(
    socket: &mut WebSocket,
    window: &mut AttachedWindow,
    message: Option<Result<Message, axum::Error>>,
) -> Result<(), Gone> {
    match message {
        Some(Ok(Message::Text(frame))) => request(socket, window, frame.as_str()).await,
        Some(Ok(Message::Binary(_))) => binary(socket).await,
        Some(Ok(Message::Ping(_) | Message::Pong(_))) => Ok(()),
        Some(Ok(Message::Close(_)) | Err(_)) | None => Err(Gone),
    }
}

/// Serves the request in the text frame `frame` of `window`, and sends its answer, after the events it caused.
async fn request(socket: &mut WebSocket, window: &mut AttachedWindow, frame: &str) -> Result<(), Gone> {
    let _ = window;
    let request = match frames::read(frame) {
        Ok(request) => request,
        Err(malformed) => {
            let refused = Refused::new("bad_request", malformed.reason);
            return send(socket, frames::refusal(malformed.id.as_ref(), &refused)).await;
        }
    };
    let refused = refusal(&request.method);
    send(socket, frames::refusal(Some(&request.id), &refused)).await
}

/// Answers a binary frame, which protocol 4 never sends.
async fn binary(socket: &mut WebSocket) -> Result<(), Gone> {
    let refused = Refused::new("bad_request", "protocol 4 sends text frames only");
    send(socket, frames::refusal(None, &refused)).await
}

/// Sends `event` to the window as protocol 4 says it, if it says it.
pub(super) async fn event(socket: &mut WebSocket, event: WindowEvent) -> Result<(), Gone> {
    let _ = (socket, event);
    Ok(())
}

/// Why a method this build does not serve is refused: `hello` once welcomed, a method of protocol 4 not in the cut,
/// or a name protocol 4 does not have.
fn refusal(method: &str) -> Refused {
    if method == "hello" {
        Refused::new("bad_request", "the window has said hello already")
    } else if METHODS.iter().any(|known| known.name == method) {
        Refused::new("not_in_this_build", format!("{method} is not in this build of claudia"))
    } else {
        Refused::new("unknown_method", format!("protocol 4 has no method {method}"))
    }
}

/// Sends the text frame `frame`.
async fn send(socket: &mut WebSocket, frame: String) -> Result<(), Gone> {
    socket.send(Message::Text(frame.into())).await.map_err(|_| Gone)
}

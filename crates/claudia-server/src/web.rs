//! The web server (D3080): the web build at `/`, and the one `WebSocket` route for documents,
//! `/api/docs/{id}/ws`, the one of the Python server's two routes the transition plan keeps.

use std::path::Path;

use axum::Router;
use axum::extract::ws::{CloseFrame, Message, WebSocketUpgrade};
use axum::response::Response;
use axum::routing::get;
use tower_http::services::{ServeDir, ServeFile};

/// The close code of a document's `WebSocket` while this build has no windows: 4501, "not in this build", after HTTP's
/// 501. For now only; Taiga #1042 fills the route (D3080).
const NOT_IN_THIS_BUILD: u16 = 4501;

/// The routes: the documents' `WebSocket`s, and the web build in `web`, if given, for every other path; a path that
/// names no file is the web client's own (`/admin`), answered with its page, `index.html`.
pub(crate) fn router(web: Option<&Path>) -> Router {
    let router = Router::new().route("/api/docs/{id}/ws", get(document_socket));
    match web {
        Some(folder) => {
            let page = ServeFile::new(folder.join("index.html"));
            router.fallback_service(ServeDir::new(folder).fallback(page))
        }
        None => router,
    }
}

/// A window's `WebSocket` on a document: accepted, and closed at once, as this build has no windows yet.
async fn document_socket(upgrade: WebSocketUpgrade) -> Response {
    upgrade.on_upgrade(|mut socket| async move {
        let close = CloseFrame {
            code: NOT_IN_THIS_BUILD,
            reason: "not in this build".into(),
        };
        // A window gone already needs no close frame.
        let _ = socket.send(Message::Close(Some(close))).await;
    })
}

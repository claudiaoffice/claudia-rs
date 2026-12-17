//! The web server (D3080): the web build at `/`, and the one `WebSocket` route for documents,
//! `/api/docs/{id}/ws`, the one of the Python server's two routes the transition plan keeps.

use std::path::Path;

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get;
use tower_http::services::{ServeDir, ServeFile};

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

/// A window's `WebSocket` on a document, refused before the upgrade as this build has no windows yet: plain HTTP,
/// so that no close code is added to protocol 4 (D3005). Taiga #1042 puts the `hello` handshake here.
async fn document_socket() -> (StatusCode, &'static str) {
    (StatusCode::NOT_IMPLEMENTED, "not in this build")
}

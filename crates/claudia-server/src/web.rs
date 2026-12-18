//! The web server (D3080): the web build at `/`, and the one `WebSocket` route for documents,
//! `/api/docs/{id}/ws`, the one of the Python server's two routes the transition plan keeps. With `--debug`, the
//! debug route of the end-to-end tests too (Taiga #1049).

mod debug_route;

use std::path::Path;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use tower_http::services::{ServeDir, ServeFile};

use crate::documents::Documents;

/// The routes: the documents' `WebSocket`s, the debug route when `debug` gives the documents to read, and the web
/// build in `web`, if given, for every other path. Without `debug`, nothing under `/debug` is served, so that no
/// path of it is taken for the web client's page.
pub(crate) fn router(web: Option<&Path>, debug: Option<Arc<Documents>>) -> Router {
    let router = Router::new()
        .route("/api/docs/{id}/ws", get(document_socket))
        .merge(debug_route::router(debug));
    match web {
        Some(folder) => {
            let page = ServeFile::new(folder.join("index.html"));
            let client = get(move |request: Request| client_page(page.clone(), request));
            router.fallback_service(ServeDir::new(folder).fallback(client))
        }
        None => router,
    }
}

/// A path of the web build that names no file: one of the web client's own, such as `/admin` or `/docs/x`, is
/// answered with its page, `index.html`; a missing file, whose last segment has an extension (`/missing.js`), is not
/// found, so that a missing asset is not taken for the page.
async fn client_page(mut page: ServeFile, request: Request) -> Response {
    let last = request.uri().path().rsplit('/').next().unwrap_or_default();
    if last.contains('.') {
        return StatusCode::NOT_FOUND.into_response();
    }
    match page.try_call(request).await {
        Ok(response) => response.map(Body::new),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// A window's `WebSocket` on a document, refused before the upgrade as this build has no windows yet: plain HTTP,
/// so that no close code is added to protocol 4 (D3005). Taiga #1042 puts the `hello` handshake here.
async fn document_socket() -> (StatusCode, &'static str) {
    (StatusCode::NOT_IMPLEMENTED, "not in this build")
}

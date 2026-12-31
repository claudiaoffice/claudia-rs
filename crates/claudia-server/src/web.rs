//! The web server (D3080): the web build at `/`, and the one `WebSocket` route for documents, `/api/docs/{id}/ws`, the
//! one of the Python server's two routes the transition plan keeps, whose windows `window` serves (Taiga #1042), and the
//! list of the documents for the front page, `/api/docs` (D3099), each one's files (D3229), and this device with its
//! places and offers, `/api/device` (D3214), and files to import, `/api/imports` (D3254), and exported ones, `/api/exports` (D3256). With
//! `--debug`, the debug route of the end-to-end tests too (Taiga #1049). Every request is checked first for coming to
//! the program's own address (Taiga #1195, D3101).

mod debug_route;
mod device;
mod document_files;
mod document_list;
mod exports;
mod imports;
mod own_address;

use std::path::Path;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{Path as AxumPath, Request};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::map_response;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde::Serialize;
use tower_http::services::{ServeDir, ServeFile};

use crate::documents::Documents;
use crate::places::Places;
use crate::window::Windows;

/// What is said when there is no web build to serve: in the log, and to a browser that asks for the page.
pub(crate) const NO_WEB_BUILD: &str =
    "no web build to serve: run `npm ci` and `npm run build` in web/, then start claudia again, or say one with --web";

/// The routes of the listener at `port`: the documents' `WebSocket`s, each window served by `windows`, the list of
/// `documents` (D3099) and their files (D3229), this device with its `places` (D3214), the debug route when `debug` gives the documents to read, and the web build in `web`, if given, for every other path. Without
/// `debug`, nothing under `/debug` is served, so that no path of it is taken for the web client's page. A request that
/// does not come to the program's own address at `port` is refused, whatever its path.
pub(crate) fn router(
    web: Option<&Path>,
    documents: Arc<Documents>,
    places: Arc<Places>,
    windows: Windows,
    debug: Option<Arc<Documents>>,
    port: u16,
) -> Router {
    let device = device::Device {
        documents: Arc::clone(&documents),
        places,
        stopping: windows.stopping(),
    };
    let importing = imports::Importing {
        imports: windows.imports(),
        stopping: windows.stopping(),
    };
    let exports = windows.exports();
    let socket = move |upgrade: WebSocketUpgrade, AxumPath(id): AxumPath<String>| {
        let windows = windows.clone();
        async move { windows.open(upgrade, id) }
    };
    let router = Router::new()
        .route("/api/docs/{id}/ws", get(socket))
        .merge(document_list::router(Arc::clone(&documents)))
        .merge(document_files::router(documents))
        .merge(device::router(device))
        .merge(imports::router(importing))
        .merge(exports::router(exports))
        .merge(debug_route::router(debug));
    let router = match web {
        Some(folder) => {
            let page = ServeFile::new(folder.join("index.html"));
            let client = get(move |request: Request| client_page(page.clone(), request));
            let build = Router::new()
                .fallback_service(ServeDir::new(folder).fallback(client))
                .layer(map_response(never_kept));
            router.fallback_service(build)
        }
        None => router.route("/", get(async || (StatusCode::NOT_FOUND, NO_WEB_BUILD))),
    };
    own_address::only_for_own_address(router, port)
}

/// `response` of the web build, which no browser and no desktop client is to keep: after an update they would show the
/// pages of before it. Asking whether a file is newer does not help, as a package's files can be older than those they replace.
async fn never_kept(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// `answer` in JSON.
fn json(status: StatusCode, answer: &impl Serialize) -> Response {
    // Fails only for a map whose keys are not strings, which no answer has.
    let body = serde_json::to_string(answer).unwrap_or_default();
    (status, [(header::CONTENT_TYPE, "application/json")], body).into_response()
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

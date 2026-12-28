//! Fetching an exported file, `POST /api/exports` (D3256). The window made it over its `WebSocket` and was given what names it:
//! no route gives out a document by its id. It stands in the body, so that it is in no address, history or log, and no
//! browser keeps the answer.

use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use claudia_office::FileFormat;
use claudia_protocol::exports::FetchFile;

use crate::exports::Exports;

/// The route to the files `exports` holds.
pub(super) fn router(exports: Arc<Exports>) -> Router {
    Router::new().route("/api/exports", post(fetch)).with_state(exports)
}

async fn fetch(State(exports): State<Arc<Exports>>, body: Bytes) -> Response {
    let Ok(FetchFile { export }) = serde_json::from_slice(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Some(file) = exports.held.find(&export) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let headers = [
        (header::CONTENT_TYPE, media_type(file.format)),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    (headers, file.bytes.clone()).into_response()
}

fn media_type(format: FileFormat) -> &'static str {
    match format {
        FileFormat::Docx => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        FileFormat::Odt => "application/vnd.oasis.opendocument.text",
    }
}

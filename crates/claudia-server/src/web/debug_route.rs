//! The debug route (Taiga #1049, D3101), served only with `--debug`: each open document's fingerprint, which the
//! end-to-end tests compare across devices. It answers with the document's content: no log may hold what it answers
//! (coding standards §6), and the tests read it only for documents they made.

use std::sync::Arc;

use axum::Router;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get};
use serde::Serialize;

use crate::documents::Documents;
use crate::host::MainFingerprint;
use crate::program::DocumentId;

/// The routes under `/debug`: the fingerprints of the documents in `documents`, if given. Every other path under
/// `/debug`, and all of them without `documents`, is not found, whatever the method.
pub(super) fn router(documents: Option<Arc<Documents>>) -> Router {
    let not_found = || async { StatusCode::NOT_FOUND };
    let router = Router::new()
        .route("/debug", any(not_found))
        .route("/debug/", any(not_found))
        .route("/debug/{*rest}", any(not_found));
    match documents {
        Some(documents) => router.merge(
            Router::new()
                .route("/debug/documents/{id}/fingerprint", get(fingerprint))
                .with_state(documents),
        ),
        None => router,
    }
}

/// What one device shows of one document: main's fingerprint, and the place of its author, which Taiga #1063 keeps
/// (`place.toml`); always `null` until then. Each a field of its own, so that the tests compare mains across devices
/// and each device's place apart.
#[derive(Debug, Serialize)]
struct DeviceFingerprint {
    /// The document's id.
    document: String,
    /// Main's fingerprint.
    main: MainFingerprint,
    /// The place of this device's author (D3057); `None` until Taiga #1063.
    author_place: Option<()>,
}

/// The fingerprint of the document `id`, in JSON; not found when no document host of it runs, as for a path that names
/// no document in its one form (D3110), which is parsed here only.
async fn fingerprint(State(documents): State<Arc<Documents>>, Path(id): Path<String>) -> Response {
    let Ok(id) = id.parse::<DocumentId>() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(main) = documents.debug_fingerprint(id).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let answer = DeviceFingerprint {
        document: id.to_string(),
        main,
        author_place: None,
    };
    // Fails only for a map whose keys are not strings, which the fingerprint has none of.
    let body = serde_json::to_string(&answer).unwrap_or_default();
    ([(header::CONTENT_TYPE, "application/json")], body).into_response()
}

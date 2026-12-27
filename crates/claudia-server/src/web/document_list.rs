//! The list of this device's documents, `GET /api/docs`, for the front page (D3099). It answers with the documents'
//! names, which are the person's own words: no log may hold what it answers (coding standards §6).

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use claudia_core::storage::Store;
use serde::Serialize;

use crate::documents::Documents;

/// The one app whose documents this program serves yet.
const APP: &str = "composes";

/// How long the list waits for the documents to answer: one that takes longer, as while its long file is read, is
/// listed without its name.
const WITHIN: Duration = Duration::from_secs(1);

/// The route of the list of `documents`.
pub(super) fn router<S: Store + Send + 'static>(documents: Arc<Documents<S>>) -> Router
where
    S::Error: Send + Sync + 'static,
{
    Router::new().route("/api/docs", get(list::<S>)).with_state(documents)
}

/// The list as the front page reads it, in the shape the predecessor's server answered.
#[derive(Serialize)]
struct List {
    /// The app this program serves.
    app: &'static str,
    /// Every app it serves.
    apps: [&'static str; 1],
    documents: Vec<Listed>,
    /// What the files are called that an older version of claudia made, which this one can't open.
    made_by_older_version: Vec<String>,
}

/// A document of the list.
#[derive(Serialize)]
struct Listed {
    id: String,
    app: &'static str,
    /// Empty when the document has no name, or did not say it in time.
    name: String,
    /// When its last step was made, in whole seconds since 1970; `null` when the document did not say in time.
    modified: Option<u64>,
    /// How many of this device's windows are on it.
    online: usize,
}

async fn list<S: Store + Send + 'static>(State(documents): State<Arc<Documents<S>>>) -> Response
where
    S::Error: Send + Sync + 'static,
{
    // What a person just did in the working folder shows at once. When the folder cannot be read, or slowly, the list is
    // what is known.
    let _ = tokio::time::timeout(WITHIN, documents.look_again()).await;
    let made_by_older_version = documents.data().working().made_by_older_versions();
    let documents = documents
        .overviews(WITHIN)
        .await
        .into_iter()
        .map(|(id, overview)| Listed {
            id: id.to_string(),
            app: APP,
            modified: overview.as_ref().map(|known| known.changed),
            online: overview.as_ref().map_or(0, |known| known.windows),
            name: overview.and_then(|known| known.name).unwrap_or_default(),
        })
        .collect();
    let list = List {
        app: APP,
        apps: [APP],
        documents,
        made_by_older_version,
    };
    // Fails only for a map whose keys are not strings, which the list has none of.
    let body = serde_json::to_string(&list).unwrap_or_default();
    ([(header::CONTENT_TYPE, "application/json")], body).into_response()
}

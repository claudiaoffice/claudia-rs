//! A document's files, `/api/docs/{id}/files` (D3229): the front page asks for them as the person opens the document, and
//! says which one to go on with. File names are the documents' own: no log may hold what it answers (coding standards §6).

use std::path::Path;
use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path as AxumPath, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use claudia_core::storage::Store;
use serde::{Deserialize, Serialize};

use crate::documents::{ChoiceRefusal, Documents};
use crate::program::{DocumentId, SET_ASIDE};

/// The route of the files of `documents`.
pub(super) fn router<S: Store + Send + 'static>(documents: Arc<Documents<S>>) -> Router
where
    S::Error: Send + Sync + 'static,
{
    Router::new()
        .route("/api/docs/{id}/files", get(files::<S>).post(go_on_with::<S>))
        .with_state(documents)
}

/// The files of a document.
#[derive(Serialize)]
struct Answer {
    /// The working folder as a person knows it: its name after that of the folder it is in.
    folder: String,
    /// The folder in it that the files not chosen are moved to.
    set_aside: &'static str,
    /// The one in use first, then the one changed last.
    files: Vec<File>,
}

#[derive(Serialize)]
struct File {
    name: String,
    /// When its last step was made, in whole seconds since 1970; `null` when the file cannot be read.
    modified: Option<u64>,
    in_use: bool,
}

/// What the person chose.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    /// The name of the file to go on with.
    open: String,
    /// The names of the files to set aside: those the person was told of.
    set_aside: Vec<String>,
}

/// Why the choice was not carried out, for the page to put into words.
#[derive(Serialize)]
struct Refused {
    error: &'static str,
}

async fn files<S: Store + Send + 'static>(
    State(documents): State<Arc<Documents<S>>>,
    AxumPath(id): AxumPath<String>,
) -> Response
where
    S::Error: Send + Sync + 'static,
{
    let Ok(id) = id.parse::<DocumentId>() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(files) = documents.files_of(id).await else {
        return refused(StatusCode::INTERNAL_SERVER_ERROR, "folder_unreadable");
    };
    let files = files.into_iter().map(|file| File {
        name: file.name,
        modified: file.changed,
        in_use: file.in_use,
    });
    let answer = Answer {
        folder: as_known(documents.data().working_folder()),
        set_aside: SET_ASIDE,
        files: files.collect(),
    };
    json(StatusCode::OK, &answer)
}

async fn go_on_with<S: Store + Send + 'static>(
    State(documents): State<Arc<Documents<S>>>,
    AxumPath(id): AxumPath<String>,
    body: Bytes,
) -> Response
where
    S::Error: Send + Sync + 'static,
{
    let Ok(id) = id.parse::<DocumentId>() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(choice) = serde_json::from_slice::<Choice>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    // In a task of its own, so that a page that goes away does not leave it half done.
    let chosen = tokio::spawn(async move { documents.go_on_with(id, &choice.open, choice.set_aside).await });
    match chosen.await {
        Ok(Ok(())) => StatusCode::NO_CONTENT.into_response(),
        Ok(Err(why)) => refused(StatusCode::CONFLICT, code(why)),
        Err(_) => refused(StatusCode::INTERNAL_SERVER_ERROR, code(ChoiceRefusal::CannotBeOpened)),
    }
}

fn refused(status: StatusCode, error: &'static str) -> Response {
    json(status, &Refused { error })
}

fn json(status: StatusCode, answer: &impl Serialize) -> Response {
    // Fails only for a map whose keys are not strings, which no answer has.
    let body = serde_json::to_string(answer).unwrap_or_default();
    (status, [(header::CONTENT_TYPE, "application/json")], body).into_response()
}

const fn code(why: ChoiceRefusal) -> &'static str {
    match why {
        ChoiceRefusal::Changed => "changed",
        ChoiceRefusal::OpenInAWindow => "open_in_a_window",
        ChoiceRefusal::CannotBeOpened => "cannot_be_opened",
        ChoiceRefusal::CannotBeSetAside => "cannot_be_set_aside",
    }
}

/// The last two names of `folder`: "Documents/Claudia", as the rest of the path tells a person nothing.
fn as_known(folder: &Path) -> String {
    let name = |path: &Path| path.file_name().map(|name| name.to_string_lossy().into_owned());
    let names = folder.parent().and_then(name).into_iter().chain(name(folder));
    names.collect::<Vec<_>>().join(std::path::MAIN_SEPARATOR_STR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_told_by_its_last_two_names() {
        let separator = std::path::MAIN_SEPARATOR_STR;
        let path: std::path::PathBuf = ["home", "ana", "Documents", "Claudia"].iter().collect();
        assert_eq!(as_known(&path), ["Documents", "Claudia"].join(separator));
        assert_eq!(as_known(Path::new("Claudia")), "Claudia");
    }
}

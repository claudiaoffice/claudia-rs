//! Importing a file, `POST /api/imports` (D3254): the page sends the file as the body, with its name in a header, and is told
//! what will not come along, or why it can't be imported. The answer then stays open: what was read is held exactly as
//! long. So Cancel, a closed window and one that crashed are the same here, in each phase: the page's end of the
//! connection goes. File names, words and losses are a person's own: no log may hold what it reads or answers (coding
//! standards §6).

use std::sync::Arc;

use axum::Router;
use axum::body::{Body, BodyDataStream, Bytes};
use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use claudia_office::{FileFormat, Loss, LossEffect, LossKind};
use claudia_protocol::imports::{
    FileToImport, ImportEnd, ImportEnded, ImportLoss, ImportLossEffect, ImportLossKind, ImportRefusal, ImportRefused,
    ImportedFormat,
};
use futures_util::{StreamExt, stream};
use serde::Serialize;
use tokio::sync::watch;

use super::json;
use crate::imports::{HeldImport, Imports, ReadFile, Refused};

/// The header with the file's name, percent-encoded, as headers hold only ASCII. A page of another site cannot send one
/// without being asked first, which nothing here answers.
const FILE_NAME: &str = "x-claudia-name";

/// The most characters of a document's name that is suggested: what a hello takes (D3097).
const LONGEST_NAME: usize = 200;

/// What the route needs.
#[derive(Clone)]
pub(super) struct Importing {
    pub(super) imports: Arc<Imports>,
    /// Set as the program stops.
    pub(super) stopping: watch::Receiver<bool>,
}

/// The route of `importing`.
pub(super) fn router(importing: Importing) -> Router {
    Router::new()
        .route("/api/imports", post(import))
        // It has a limit of its own, which tells the page why.
        .layer(DefaultBodyLimit::disable())
        .with_state(importing)
}

async fn import(State(importing): State<Importing>, request: Request) -> Response {
    let mut stopping = importing.stopping.clone();
    tokio::select! {
        biased;
        () = stopped(&mut stopping) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        answer = importing.answer(request) => answer,
    }
}

/// Completes once `stopping` is set, or its sender is gone.
async fn stopped(stopping: &mut watch::Receiver<bool>) {
    let _ = stopping.wait_for(|stopping| *stopping).await;
}

impl Importing {
    async fn answer(self, request: Request) -> Response {
        let (head, body) = request.into_parts();
        let Some(name) = file_name(&head.headers) else {
            return refused(ImportRefusal::BadRequest.into(), None);
        };
        let most = self.imports.limits.file.file_size;
        let body = body.into_data_stream();
        if length(&head.headers).is_some_and(|length| length > most) {
            return self.too_large(body).await;
        }
        // Before the first byte is taken in, so that those who wait hold no file. The semaphore is never closed.
        let Ok(permit) = Arc::clone(&self.imports.at_a_time).acquire_owned().await else {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        };
        let receive_for = self.imports.limits.receive_for;
        let bytes = match tokio::time::timeout(receive_for, self.receive(body)).await {
            Ok(Received::Whole(bytes)) => bytes,
            Ok(Received::TooLarge(rest)) => {
                drop(permit);
                return self.too_large(rest).await;
            }
            Ok(Received::Broken) | Err(_) => return refused(ImportRefusal::TookTooLong.into(), None),
        };
        let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        match self.imports.read(name, bytes, permit).await {
            Ok(read) => self.hold(read, size),
            Err(why) => refused(why, None),
        }
    }

    /// Takes in the file of `body`, up to the largest there may be.
    async fn receive(&self, mut body: BodyDataStream) -> Received {
        let most = usize::try_from(self.imports.limits.file.file_size).unwrap_or(usize::MAX);
        let mut bytes = Vec::new();
        loop {
            match self.next_of(&mut body).await {
                Some(Ok(more)) if more.len() > most - bytes.len() => return Received::TooLarge(body),
                Some(Ok(more)) => bytes.extend_from_slice(&more),
                Some(Err(Interrupted)) => return Received::Broken,
                None => return Received::Whole(bytes),
            }
        }
    }

    /// The next bytes of `body`; `None` at its end.
    async fn next_of(&self, body: &mut BodyDataStream) -> Option<Result<Bytes, Interrupted>> {
        match tokio::time::timeout(self.imports.limits.silent_for, body.next()).await {
            Ok(next) => next.map(|bytes| bytes.map_err(|_| Interrupted)),
            Err(_) => Some(Err(Interrupted)),
        }
    }

    /// Refuses a file that is too large, once the rest of it has come and was let go: a browser that still sends would
    /// not read the answer.
    async fn too_large(&self, mut rest: BodyDataStream) -> Response {
        let rest_comes = async { while let Some(Ok(_)) = self.next_of(&mut rest).await {} };
        let _ = tokio::time::timeout(self.imports.limits.receive_for, rest_comes).await;
        let most = self.imports.limits.file.file_size;
        refused(ImportRefusal::FileTooLarge.into(), Some(most))
    }

    /// Holds what was read of a file of `size` bytes, and answers with it, for as long as the page keeps the answer open.
    fn hold(self, read: ReadFile, size: u64) -> Response {
        let ReadFile {
            name,
            format,
            app,
            report,
            start,
        } = read;
        let held = match self.imports.held.hold(start) {
            Ok(held) => held,
            Err(error) => {
                tracing::error!(%error, "a file for import could not be held");
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
        };
        let first = line(&FileToImport {
            import: held.token().to_owned(),
            suggested_name: suggested_name(&name),
            name,
            format: format_code(format),
            app,
            size,
            losses: report.losses().map(loss).collect(),
        });
        let held_for = self.imports.limits.held_for;
        let told = stream::once(std::future::ready(first));
        let ends = stream::once(async move {
            line(&ImportEnded {
                ended: end_of(held, held_for, self.stopping).await,
            })
        });
        let lines = told.chain(ends).map(Ok::<_, std::convert::Infallible>);
        let headers = [
            (header::CONTENT_TYPE, "application/x-ndjson"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ];
        (headers, Body::from_stream(lines)).into_response()
    }
}

/// What came of a file.
enum Received {
    Whole(Vec<u8>),
    /// More than is taken in; the rest is still to come.
    TooLarge(BodyDataStream),
    /// The page went, or sent nothing for too long.
    Broken,
}

/// The page went, or sent nothing for too long.
struct Interrupted;

/// Completes once `held` ends, with why; it is held no more then.
async fn end_of(mut held: HeldImport, held_for: std::time::Duration, mut stopping: watch::Receiver<bool>) -> ImportEnd {
    tokio::select! {
        biased;
        end = held.ended() => end,
        () = stopped(&mut stopping) => ImportEnd::Stopping,
        () = tokio::time::sleep(held_for) => ImportEnd::Expired,
    }
}

/// `answer` as a line of JSON.
fn line(answer: &impl Serialize) -> String {
    // Fails only for a map whose keys are not strings, which no answer has.
    serde_json::to_string(answer).unwrap_or_default() + "\n"
}

fn refused(refused: Refused, most_bytes: Option<u64>) -> Response {
    let status = match refused.why {
        ImportRefusal::BadRequest => StatusCode::BAD_REQUEST,
        ImportRefusal::FileTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
        _ => StatusCode::UNPROCESSABLE_ENTITY,
    };
    let answer = ImportRefused {
        error: refused.why,
        named_as: refused.named_as.map(format_code),
        looks_like: refused.looks_like,
        most_bytes,
    };
    json(status, &answer)
}

/// The file's name in `headers`; `None` when there is none, or it cannot be read.
fn file_name(headers: &HeaderMap) -> Option<String> {
    let encoded = headers.get(FILE_NAME)?.to_str().ok()?;
    let name = percent_encoding::percent_decode_str(encoded).decode_utf8().ok()?;
    Some(name.into_owned())
}

/// The length that `headers` say the body has.
fn length(headers: &HeaderMap) -> Option<u64> {
    headers.get(header::CONTENT_LENGTH)?.to_str().ok()?.parse().ok()
}

/// What a document made of the file `name` could be called: as the file, without its ending.
fn suggested_name(name: &str) -> String {
    // As docx, dotm or odt; not the last word of "Letter to Mr. Smith" or "Plan v1.25", files that have none.
    let is_ending = |ending: &str| {
        matches!(ending.len(), 3..=4) && ending.chars().all(|character| character.is_ascii_alphanumeric())
    };
    let without_ending = match name.rsplit_once('.') {
        Some((before, ending)) if is_ending(ending) => before,
        _ => name,
    };
    let short: String = without_ending.trim().chars().take(LONGEST_NAME).collect();
    short.trim_end().to_owned()
}

fn format_code(format: FileFormat) -> ImportedFormat {
    match format {
        FileFormat::Docx => ImportedFormat::Docx,
        FileFormat::Odt => ImportedFormat::Odt,
    }
}

fn loss(loss: &Loss) -> ImportLoss {
    ImportLoss {
        kind: loss_kind(loss.kind()),
        effect: match loss.effect() {
            LossEffect::Gone => ImportLossEffect::Gone,
            LossEffect::Changed => ImportLossEffect::Changed,
        },
        count: loss.count().get(),
        details: loss.details().map(str::to_owned).collect(),
    }
}

fn loss_kind(kind: LossKind) -> ImportLossKind {
    match kind {
        LossKind::Comment => ImportLossKind::Comment,
        LossKind::HeaderOrFooter => ImportLossKind::HeaderOrFooter,
        LossKind::Macro => ImportLossKind::Macro,
        LossKind::Picture => ImportLossKind::Picture,
        LossKind::Drawing => ImportLossKind::Drawing,
        LossKind::Chart => ImportLossKind::Chart,
        LossKind::EmbeddedFile => ImportLossKind::EmbeddedFile,
        LossKind::DigitalSignature => ImportLossKind::DigitalSignature,
        LossKind::TextLook => ImportLossKind::TextLook,
        LossKind::PageLayout => ImportLossKind::PageLayout,
        LossKind::TrackedChange => ImportLossKind::TrackedChange,
        LossKind::Table => ImportLossKind::Table,
        LossKind::FormField => ImportLossKind::FormField,
        LossKind::TextBox => ImportLossKind::TextBox,
        LossKind::Link => ImportLossKind::Link,
        LossKind::UpdatingField => ImportLossKind::UpdatingField,
        LossKind::Formula => ImportLossKind::Formula,
        LossKind::Symbol => ImportLossKind::Symbol,
        LossKind::HiddenText => ImportLossKind::HiddenText,
        LossKind::Footnote => ImportLossKind::Footnote,
        LossKind::SomethingUnknown => ImportLossKind::SomethingUnknown,
    }
}

#[cfg(test)]
mod tests;

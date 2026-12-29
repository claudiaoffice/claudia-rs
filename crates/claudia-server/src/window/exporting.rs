//! The export of one window (D3256): `export_office` and `cancel_export`. The file is made beside the window's other requests,
//! which go on, so `export_office` is answered later than those that came after it. The window has one file at most, held as
//! long as this lives: a window that closes or crashes ends it with its task.

use std::pin::Pin;
use std::sync::Arc;

use claudia_office::FileFormat;
use claudia_protocol::command_event::RequestId;
use claudia_protocol::errors::{ErrorCode, ProtocolError};
use claudia_protocol::exports::{ExportOffice, FileToSave};
use claudia_protocol::office_files::FileFormat as NamedFormat;
use serde_json::Value;
use tokio::time::Instant;

use super::dispatch::error;
use super::methods::{Answer, parameters, result};
use crate::exports::{Exports, HeldExport, NotExported};
use crate::host::AttachedWindow;
use crate::office_files::{DocumentToExport, to_protocol};

/// Makes a file.
type Making = Pin<Box<dyn Future<Output = Result<HeldExport, NotExported>> + Send>>;

/// What a window exports now.
pub(super) struct WindowExport {
    exports: Arc<Exports>,
    now: Now,
}

enum Now {
    Nothing,
    /// The file is made for the request `id`.
    Making {
        id: RequestId,
        file: Making,
    },
    /// The file is there to be fetched.
    Held {
        file: HeldExport,
        until: Instant,
    },
}

/// The request of an export that has its answer.
pub(super) type Answered = (RequestId, Answer);

impl WindowExport {
    /// A window that exports nothing yet, with `exports`.
    pub(super) fn new(exports: Arc<Exports>) -> Self {
        Self {
            exports,
            now: Now::Nothing,
        }
    }

    /// `export_office`, the request `id`: takes the document as `window` shows it now, and begins to make the file, in place of
    /// the export before. Returns that one's answer if it still waited; its own comes from [`next`](Self::next).
    pub(super) fn start(&mut self, window: &AttachedWindow, id: RequestId, params: Value) -> Vec<Answered> {
        let ExportOffice { format } = match parameters(params) {
            Ok(asked) => asked,
            Err(refused) => return vec![(id, Err(refused))],
        };
        let given_up = self.cancel();
        // Asked at once, so that what is typed after this request is not in the file.
        let text = window.text_to_export();
        let document = async move { text.await.map(DocumentToExport::Text) };
        let file = Box::pin(Arc::clone(&self.exports).make(of_protocol(format), document));
        self.now = Now::Making { id, file };
        given_up.into_iter().collect()
    }

    /// `cancel_export`: stops what is made and forgets what is held. Returns the answer of the export that still waited.
    pub(super) fn cancel(&mut self) -> Option<Answered> {
        match std::mem::replace(&mut self.now, Now::Nothing) {
            Now::Making { id, .. } => Some((id, Err(error(ErrorCode::ExportCancelled, "the export was given up")))),
            Now::Nothing | Now::Held { .. } => None,
        }
    }

    /// The answer of the export going on, once its file is made or cannot be; until then, and with none going on, it forgets a
    /// file held for too long. Dropping it loses nothing.
    pub(super) async fn next(&mut self) -> Answered {
        loop {
            match &mut self.now {
                Now::Nothing => return std::future::pending().await,
                Now::Making { id, file } => {
                    let made = file.await;
                    let id = id.clone();
                    let answer = match made {
                        Ok(file) => {
                            let answer = result(&to_save(&file));
                            let until = Instant::now() + self.exports.limits.held_for;
                            self.now = Now::Held { file, until };
                            answer
                        }
                        Err(why) => {
                            self.now = Now::Nothing;
                            Err(refusal(why))
                        }
                    };
                    return (id, answer);
                }
                Now::Held { file, until } => {
                    tokio::select! {
                        () = tokio::time::sleep_until(*until) => {}
                        _ = file.hold.ended() => {}
                    }
                    self.now = Now::Nothing;
                }
            }
        }
    }
}

fn to_save(file: &HeldExport) -> FileToSave {
    FileToSave {
        export: file.hold.token().to_owned(),
        format: to_protocol::file_format(file.format),
        size: file.size,
        losses: to_protocol::losses(&file.report),
    }
}

fn of_protocol(format: NamedFormat) -> FileFormat {
    match format {
        NamedFormat::Docx => FileFormat::Docx,
        NamedFormat::Odt => FileFormat::Odt,
    }
}

fn refusal(why: NotExported) -> ProtocolError {
    match why {
        NotExported::NotThisFormat => error(
            ErrorCode::NotInThisBuild,
            "this build of claudia exports no such files of this document",
        ),
        NotExported::DocumentClosed => error(ErrorCode::Restarted, "the document closed; connect again"),
        NotExported::Failed => error(ErrorCode::ExportFailed, "the file could not be made"),
    }
}

#[cfg(test)]
mod tests;

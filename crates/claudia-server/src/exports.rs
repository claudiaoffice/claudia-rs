//! Exporting documents to files of other programs (D3256): a document as one window shows it is written into a file on a
//! thread of its own, within limits, and held until the window gives it up. Nothing here touches the disk. The words, what is
//! lost and what gives the file out reach no log (coding standards §6).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use axum::body::Bytes;
use claudia_office::{FileFormat, LossReport, OfficeFile, StopSignal, WriteError};
use tokio::sync::Semaphore;

use crate::held_by_token::{HeldByToken, Hold};
use crate::office_files::{DocumentToExport, OFFICE_FILE_FORMATS, OfficeFileFormat};

/// What exports may take of a person's own computer. The reasons are in D3256.
#[derive(Debug, Clone)]
pub(crate) struct ExportLimits {
    /// How many files are made at a time; the others wait.
    pub(crate) at_a_time: usize,
    /// How long making one may take.
    pub(crate) make_for: Duration,
    /// How many files are held; a further one takes the place of the oldest. A window has one at most.
    pub(crate) held: usize,
    /// How long one is held.
    pub(crate) held_for: Duration,
}

impl Default for ExportLimits {
    fn default() -> Self {
        Self {
            at_a_time: 2,
            make_for: Duration::from_secs(60),
            held: 8,
            held_for: Duration::from_mins(30),
        }
    }
}

/// The exports of a program: shared by the windows that ask for files and the route that gives them out.
#[derive(Debug)]
pub(crate) struct Exports {
    pub(crate) limits: ExportLimits,
    formats: &'static [OfficeFileFormat],
    pub(crate) held: Arc<HeldByToken<ExportedFile>>,
    /// A permit for each file that is made.
    pub(crate) at_a_time: Arc<Semaphore>,
}

/// A file that waits to be fetched.
pub(crate) struct ExportedFile {
    pub(crate) format: FileFormat,
    pub(crate) bytes: Bytes,
}

/// A file made and held, as long as this lives, with what the person is told before it is saved.
pub(crate) struct HeldExport {
    pub(crate) hold: Hold<ExportedFile>,
    pub(crate) format: FileFormat,
    pub(crate) size: u64,
    pub(crate) report: LossReport,
}

/// Why there is no file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NotExported {
    /// This build writes no such files, or none of documents of this app.
    NotThisFormat,
    /// The document host ended before it gave the document.
    DocumentClosed,
    /// Making it went wrong, or took too long.
    Failed,
}

impl Default for Exports {
    fn default() -> Self {
        Self::new(ExportLimits::default(), OFFICE_FILE_FORMATS)
    }
}

/// Tells the thread that writes to stop, once whoever waits for the file is gone.
struct StopOnDrop(Arc<AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Exports {
    /// Exports to files of `formats` within `limits`.
    pub(crate) fn new(limits: ExportLimits, formats: &'static [OfficeFileFormat]) -> Self {
        Self {
            held: Arc::new(HeldByToken::of_at_most(limits.held)),
            at_a_time: Arc::new(Semaphore::new(limits.at_a_time)),
            formats,
            limits,
        }
    }

    /// Makes a file of `format` from `document`, on a thread for blocking work, so that no document and no window waits for it.
    /// Dropping this stops the thread soon.
    pub(crate) async fn make(
        self: Arc<Self>,
        format: FileFormat,
        document: impl Future<Output = Option<DocumentToExport>>,
    ) -> Result<HeldExport, NotExported> {
        let write = self.formats.iter().find(|known| known.file_format == format);
        let write = write.ok_or(NotExported::NotThisFormat)?.write;
        let document = document.await.ok_or(NotExported::DocumentClosed)?;
        // The semaphore is never closed.
        let permit = Arc::clone(&self.at_a_time).acquire_owned().await;
        let permit = permit.map_err(|_| NotExported::Failed)?;
        let nobody_waits = Arc::new(AtomicBool::new(false));
        let _stops = StopOnDrop(Arc::clone(&nobody_waits));
        let make_for = self.limits.make_for;
        let making = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let begun = Instant::now();
            let stop = StopSignal::new(move || nobody_waits.load(Ordering::Relaxed) || begun.elapsed() >= make_for);
            write(document, stop)
        });
        let written = making.await.map_err(|_| {
            // A mistake of claudia's, which must not end more than this export. Not what it said: that may be the text's words.
            tracing::error!("writing a file for export panicked");
            NotExported::Failed
        })?;
        let file = written.ok_or(NotExported::NotThisFormat)?;
        self.hold(format, file.map_err(failed)?)
    }

    fn hold(&self, format: FileFormat, OfficeFile { bytes, report }: OfficeFile) -> Result<HeldExport, NotExported> {
        let bytes = Bytes::from(bytes);
        let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        let hold = self.held.hold(ExportedFile { format, bytes }).map_err(|error| {
            tracing::error!(%error, "an exported file could not be held");
            NotExported::Failed
        })?;
        Ok(HeldExport {
            hold,
            format,
            size,
            report,
        })
    }
}

fn failed(error: WriteError) -> NotExported {
    tracing::warn!(%error, "a file for export could not be made");
    NotExported::Failed
}

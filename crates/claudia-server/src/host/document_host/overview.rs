//! What the front page's list says of a document (D3099).

use std::path::Path;

use claudia_core::people::DocumentApp;
use claudia_core::storage::{CoverLine, Store};

use super::DocumentHost;
use crate::Error;
use crate::host::MainFingerprint;
use crate::program::DocumentId;

/// What the list of documents says of one.
#[derive(Clone, PartialEq, Eq)]
pub struct DocumentOverview {
    /// What it is called; `None` when it has no name, or this device doesn't know it yet (D3277).
    pub name: Option<String>,
    /// The app it belongs to.
    pub app: DocumentApp,
    /// When this device last kept a step of it, in whole seconds since 1970; until then when it was created, as far as is known.
    pub changed: u64,
    /// How many of this device's windows are on it.
    pub windows: usize,
}

impl std::fmt::Debug for DocumentOverview {
    /// Leaves the name out, so that it reaches no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DocumentOverview")
            .field("app", &self.app)
            .field("changed", &self.changed)
            .field("windows", &self.windows)
            .finish_non_exhaustive()
    }
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// The document as the list of documents shows it now, by its cover: nothing of the document is read for it.
    #[must_use]
    pub(crate) fn overview(&self) -> DocumentOverview {
        DocumentOverview {
            windows: self.windows.len(),
            ..overview_by(self.cover.as_ref(), self.changed)
        }
    }

    /// Main's fingerprint (D3100), for the debug route; `None` while the document is locked, as this device can't read it.
    #[must_use]
    pub fn main_fingerprint(&self) -> Option<MainFingerprint> {
        self.replica().map(MainFingerprint::of)
    }
}

/// The document `id` as the claudia file at `file` has it, by its cover, with no trace (D3229); and how many steps the file has.
///
/// # Errors
///
/// When the file cannot be read, is damaged, or holds another document.
pub(crate) fn read_overview(id: DocumentId, file: &Path) -> Result<(DocumentOverview, usize), Error> {
    let read = claudia_document_file::cover_in(file).map_err(|error| Error::Document(Box::new(error)))?;
    if read.document != id.creating_step() {
        return Err(Error::OtherDocument);
    }
    let overview = overview_by(read.cover.as_ref(), None);
    Ok((overview, read.steps))
}

/// What `cover` says, with no window on the document, which last `changed` then, as far as this device knows better than the cover.
fn overview_by(cover: Option<&CoverLine>, changed: Option<u64>) -> DocumentOverview {
    let title = cover.map(|cover| cover.title.clone());
    let said = || cover.and_then(|cover| cover.changed.or(cover.created));
    DocumentOverview {
        name: title.filter(|title| !title.is_empty()),
        app: cover.map_or(DocumentApp::Composes, |cover| cover.app),
        changed: changed.or_else(said).unwrap_or_default(),
        windows: 0,
    }
}

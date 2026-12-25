//! What the front page's list says of a document (D3099).

use std::path::Path;

use claudia_core::replication::{AllowAll, OpeningId, Replica};
use claudia_core::storage::Store;

use super::DocumentHost;
use super::creating::name_in;
use crate::Error;
use crate::program::DocumentId;

/// What the list of documents says of one.
#[derive(Clone, PartialEq, Eq)]
pub struct DocumentOverview {
    /// What it is called; `None` when it has no name (D3097).
    pub name: Option<String>,
    /// When its latest step was made, in whole seconds since 1970, by the clock of the device that made it.
    pub changed: u64,
    /// How many of this device's windows are on it.
    pub windows: usize,
}

impl std::fmt::Debug for DocumentOverview {
    /// Leaves the name out, so that it reaches no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DocumentOverview")
            .field("changed", &self.changed)
            .field("windows", &self.windows)
            .finish_non_exhaustive()
    }
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// The document as the list of documents shows it now.
    pub(crate) fn overview(&self) -> DocumentOverview {
        DocumentOverview {
            windows: self.windows.len(),
            ..overview_of(&self.replica)
        }
    }
}

/// The document in `replica` as the list of documents shows it, with no window on it.
fn overview_of<S: Store>(replica: &Replica<S>) -> DocumentOverview {
    let steps = replica.history().steps();
    DocumentOverview {
        name: name_in(replica).map(str::to_owned),
        changed: steps.iter().map(|step| step.time).max().unwrap_or_default(),
        windows: 0,
    }
}

/// The document `id` as the claudia file at `file` has it, read whole as a document host would open it, but with no trace
/// (D3229).
///
/// # Errors
///
/// When the file cannot be read, is damaged, or holds another document.
pub(crate) fn read_overview(id: DocumentId, file: &Path) -> Result<DocumentOverview, Error> {
    let store = claudia_document_file::read(file).map_err(|error| Error::Document(Box::new(error)))?;
    // It makes no step, so which opening it is does not matter.
    let replica =
        Replica::open(OpeningId::from_random(0), store, &AllowAll).map_err(|error| Error::Document(Box::new(error)))?;
    if replica.history().creating_step() != Some(id.creating_step()) {
        return Err(Error::OtherDocument);
    }
    Ok(overview_of(&replica))
}

//! What the front page's list says of a document (D3099).

use std::path::Path;

use claudia_core::replication::{AllowAll, Replica};
use claudia_core::storage::{Keeper, Seals, Store};

use super::creating::name_in;
use super::{DocumentHost, Sealing};
use crate::Error;
use crate::host::{Have, MainFingerprint};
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
    /// The document as the list of documents shows it now. A locked one is read for it and what was read dropped again, but for what
    /// the list shows, which is kept until something comes.
    ///
    /// # Errors
    ///
    /// When a locked document cannot be read.
    pub(crate) fn overview(&mut self) -> Result<DocumentOverview, Error> {
        if let Some(replica) = self.replica() {
            return Ok(DocumentOverview {
                windows: self.windows.len(),
                ..overview_of(replica)
            });
        }
        let have = self.have();
        if let Some((_, overview)) = self.read_while_locked.as_ref().filter(|(of, _)| *of == have) {
            return Ok(overview.clone());
        }
        let overview = overview_of(&self.to_read()?);
        self.read_while_locked = Some((have, overview.clone()));
        Ok(overview)
    }

    /// Whether [`overview`](Self::overview) has to read the whole document.
    pub(crate) fn overview_reads(&self) -> bool {
        let is_read = |(of, _): &(Have, DocumentOverview)| *of == self.have();
        self.signed_in().is_none() && !self.read_while_locked.as_ref().is_some_and(is_read)
    }

    /// Main's fingerprint (D3100), for the debug route: of a locked document, read for it.
    ///
    /// # Errors
    ///
    /// When a locked document cannot be read.
    pub fn main_fingerprint(&self) -> Result<MainFingerprint, Error> {
        self.replica().map_or_else(
            || self.to_read().map(|replica| MainFingerprint::of(&replica)),
            |replica| Ok(MainFingerprint::of(replica)),
        )
    }

    /// The locked document, read as it is, everybody's steps counting, to be dropped again.
    fn to_read(&self) -> Result<Replica, Error> {
        read(self.keeper(), self.sealing.as_ref())
    }
}

/// What `keeper` keeps, sealed as `sealing` says, to be read and dropped again, everybody's steps counting.
fn read<S: Store>(keeper: &Keeper<S>, sealing: Option<&Sealing>) -> Result<Replica, Error>
where
    S::Error: Send + Sync + 'static,
{
    let failed = |error| Error::Document(Box::new(error));
    let seals = match sealing {
        None => None,
        Some(sealing) => Some(sealing.to_read(&keeper.openings().map_err(failed)?)),
    };
    let seals = seals.as_ref().map(|seals| seals as &dyn Seals);
    Replica::to_read(keeper, seals, &AllowAll).map_err(|error| Error::Document(Box::new(error)))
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
pub(crate) fn read_overview(id: DocumentId, sealing: Option<&Sealing>, file: &Path) -> Result<DocumentOverview, Error> {
    let failed = |error| Error::Document(Box::new(error));
    if claudia_document_file::document_in(file).map_err(failed)? != Some(id.creating_step()) {
        return Err(Error::OtherDocument);
    }
    let store = claudia_document_file::read(file).map_err(failed)?;
    let keeper = match sealing {
        None => Keeper::open(store),
        // What was changed in it is passed over.
        Some(sealing) => Keeper::open_checked(store, sealing.checks()).map(|(keeper, _)| keeper),
    };
    let keeper = keeper.map_err(|error| Error::Document(Box::new(error)))?;
    let replica = read(&keeper, sealing)?;
    if replica.history().creating_step() != Some(id.creating_step()) {
        return Err(Error::OtherDocument);
    }
    Ok(overview_of(&replica))
}

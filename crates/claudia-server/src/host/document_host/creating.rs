//! Creating a document (Taiga #1046): its cover, and its creating step, which names main (D3055) and holds what the
//! document starts with, whatever its app; and the check, as a document opens, that its file holds the document its folder names.

use claudia_core::replication::{AllowAll, Dot, Primitives};
use claudia_core::storage::{Keeper, Store};

use super::{DocumentHost, HostNow};
use crate::Error;
use crate::program::{DocumentFolder, DocumentId};

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Creates the document in this document host's empty replica: gives it its cover, called `name` (D3277), then makes its creating step, of `start`,
    /// which the engine of its app made (D3255), by who is signed in at
    /// `time`, in whole seconds since 1970 (D3055). Its dot is the document's id, as the opening that creates it makes no other dot first (D3110).
    ///
    /// # Errors
    ///
    /// When the replica holds a step already, or the store fails; then no step is made.
    pub fn create(&mut self, time: u64, start: Primitives, name: &str) -> Result<(), Error> {
        // Only who signed in makes something.
        let user = self.user().ok_or(Error::WrongNameOrPassword)?;
        self.give_first_cover(name, HostNow { wall_seconds: time })?;
        let replica = self.replica_mut().ok_or(Error::WrongNameOrPassword)?;
        replica
            .create(user, time, start, &AllowAll)
            .map_err(|error| Error::Document(Box::new(error)))?;
        self.list_steps();
        Ok(())
    }

    /// Whether the document has no step yet and `step` is not the creating step its folder names: kept first, it would have the
    /// document taken for another at the next start.
    pub(super) fn is_empty_and_not_begun_by(&self, step: Dot) -> bool {
        self.keeper().first_step().is_none() && self.folder.id().is_some_and(|id| id.creating_step() != step)
    }
}

/// Whether the document `keeper` keeps is the one `folder` names, by its first step: a folder copied or named anew must not serve one
/// document under another's id, which peers ask for it by (D3110, D3161); and a create that did not finish must not
/// be served as a document (D3112). One with no step otherwise, as a first replica's, or a folder opened by no id, passes. That
/// the first step is a creating step is known once it is read. Of a sealed document the file's first line says which it is, as its
/// creating step may have been taken back.
pub(super) fn check_named_by_its_folder<S: Store>(
    folder: &DocumentFolder,
    keeper: &Keeper<S>,
    is_sealed: bool,
) -> Result<(), Error> {
    match (folder.id(), keeper.first_step()) {
        (Some(id), Some(step)) if !is_sealed && id.creating_step() != step => Err(Error::OtherDocument),
        (Some(id), None) if create_not_finished(folder, id) => {
            // Not the id, which names the document (coding standards §6).
            tracing::warn!("a document whose create did not finish is refused until its folder is removed");
            Err(Error::UnfinishedDocument)
        }
        _ => Ok(()),
    }
}

/// Whether the folder of the document `id`, whose file holds no step, is what a create that did not finish leaves:
/// the opening that was to make the creating step is not this one, and it did not close cleanly (D3112). A first
/// replica that crashed (Taiga #1062) lists only openings of its own, none of which is the id's.
fn create_not_finished(folder: &DocumentFolder, id: DocumentId) -> bool {
    let creating = id.creating_step().opening;
    creating != folder.opening() && folder.not_closed_cleanly().contains(&creating)
}

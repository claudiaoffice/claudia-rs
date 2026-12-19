//! Creating a document (Taiga #1046): its creating step, which names it and main and holds the first paragraph break
//! of its text (D3055, D3045); and the check, as a document opens, that its file holds the document its folder names.

use claudia_core::replication::{AllowAll, Key, PARAGRAPH_BREAK, Primitive, Primitives, Replica};
use claudia_core::storage::Store;

use super::DocumentHost;
use crate::Error;
use crate::program::{DocumentFolder, DocumentId};

/// The name of the text the device's windows read and type in, in a compose (D3111).
const TEXT: &str = "text";

/// The key of the text the device's windows read and type in (D3111).
pub(crate) fn text() -> Key {
    Key::of_document(TEXT)
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Creates the document in this document host's empty replica: makes its creating step, of the first paragraph
    /// break of its text (D3045), by the device's author at `time`, in whole seconds since 1970 (D3055). Its dot is
    /// the document's id, as the opening that creates it makes no other dot first (D3110).
    ///
    /// # Errors
    ///
    /// When the replica holds a step already, or the store fails; then no step is made.
    pub fn create(&mut self, time: u64) -> Result<(), Error> {
        let first_break = Primitives(vec![Primitive::Insert {
            sequence: text(),
            after: None,
            text: PARAGRAPH_BREAK.to_string(),
        }]);
        self.replica
            .create(self.folder.author(), time, first_break, &AllowAll)
            .map_err(|error| Error::Document(Box::new(error)))?;
        Ok(())
    }
}

/// `replica`, if the document it holds is the one `folder` names: a folder copied or named anew must not serve one
/// document under another's id, which peers ask for it by (D3110, D3161); and a create that did not finish must not
/// be served as a document (D3112). A replica with no creating step otherwise, as a first replica's, or a folder
/// opened by no id, passes.
pub(super) fn named_by_its_folder<S: Store>(folder: &DocumentFolder, replica: Replica<S>) -> Result<Replica<S>, Error> {
    let creating_step = replica.history().creating_step();
    match (folder.id(), creating_step) {
        (Some(id), Some(step)) if id.creating_step() != step => Err(Error::OtherDocument),
        (Some(id), None) if create_not_finished(folder, id) => {
            // Not the id, which names the document (coding standards §6).
            tracing::warn!("a document whose create did not finish is refused until its folder is removed");
            Err(Error::UnfinishedDocument)
        }
        _ => Ok(replica),
    }
}

/// Whether the folder of the document `id`, whose file holds no step, is what a create that did not finish leaves:
/// the opening that was to make the creating step is not this one, and it did not close cleanly (D3112). A first
/// replica that crashed (Taiga #1062) lists only openings of its own, none of which is the id's.
fn create_not_finished(folder: &DocumentFolder, id: DocumentId) -> bool {
    let creating = id.creating_step().opening;
    creating != folder.opening() && folder.not_closed_cleanly().contains(&creating)
}

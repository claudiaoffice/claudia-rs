//! Creating a document (Taiga #1046): its creating step, which names it and main and holds the first paragraph break
//! of its text (D3055, D3045); and the check, as a document opens, that its file holds the document its folder names.

use claudia_core::replication::{AllowAll, Key, PARAGRAPH_BREAK, Primitive, Primitives, Replica, Value};
use claudia_core::storage::{SealedStep, Store};

use super::DocumentHost;
use crate::Error;
use crate::program::{DocumentFolder, DocumentId};

/// The name of the text the device's windows read and type in, in a compose (D3111).
const TEXT: &str = "body";

/// The register of the document that holds its name (D3097).
const NAME: &str = "name";

/// The names a person gives as they create a document, each empty when they give none.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct NewDocumentNames {
    /// What the document is called, kept in the document, so that it travels with it (D3097).
    pub document: String,
    /// The author's name, kept beside the document on this device (D3098).
    pub author: String,
}

impl std::fmt::Debug for NewDocumentNames {
    /// Leaves the names out, so that they reach no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewDocumentNames").finish_non_exhaustive()
    }
}

/// The key of the text the device's windows read and type in (D3111).
pub(crate) fn text() -> Key {
    Key::of_document(TEXT)
}

/// The name the creating step `step` gives its document (D3097), as it came from another device; `None` when it gives
/// none, or cannot be read. Never log it (coding standards §6).
pub(in crate::host) fn name_given_in(step: &SealedStep) -> Option<String> {
    let register = Key::of_document(NAME);
    step.unseal()
        .ok()?
        .payload
        .0
        .into_iter()
        .find_map(|primitive| match primitive {
            Primitive::Set {
                register: set,
                value: Some(Value::Text(name)),
                ..
            } if set == register => Some(name),
            _ => None,
        })
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Creates the document in this document host's empty replica: makes its creating step, of the first paragraph
    /// break of its text (D3045) and its name `name`, if that is not empty (D3097), by the device's author at `time`, in
    /// whole seconds since 1970 (D3055). Its dot is
    /// the document's id, as the opening that creates it makes no other dot first (D3110).
    ///
    /// # Errors
    ///
    /// When the replica holds a step already, or the store fails; then no step is made.
    pub fn create(&mut self, time: u64, name: &str) -> Result<(), Error> {
        let mut primitives = vec![Primitive::Insert {
            sequence: text(),
            after: None,
            text: PARAGRAPH_BREAK.to_string(),
        }];
        if !name.is_empty() {
            primitives.push(Primitive::Set {
                register: Key::of_document(NAME),
                value: Some(Value::Text(name.to_owned())),
                replaces: Vec::new(),
            });
        }
        self.replica
            .create(self.folder.author(), time, Primitives(primitives), &AllowAll)
            .map_err(|error| Error::Document(Box::new(error)))?;
        self.list_steps();
        Ok(())
    }

    /// What the document is called, on main (D3097); `None` when it has no name. Never log it (coding standards §6).
    pub(crate) fn document_name(&self) -> Option<&str> {
        name_in(&self.replica)
    }
}

/// What the document in `replica` is called, on main (D3097); `None` when it has no name.
pub(super) fn name_in<S: Store>(replica: &Replica<S>) -> Option<&str> {
    match replica.content().registers().value(&Key::of_document(NAME)) {
        Some(Value::Text(name)) => Some(name),
        _ => None,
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

#[cfg(test)]
mod tests {
    use claudia_core::replication::{AuthorId, OpeningId};

    use super::*;

    #[test]
    fn the_name_given_is_the_documents_name_and_no_other_word_kept_in_the_step() {
        let set = |register: &str, value: &str| Primitive::Set {
            register: Key::of_document(register),
            value: Some(Value::Text(value.to_owned())),
            replaces: Vec::new(),
        };
        let given = |primitives| {
            let mut peer = Replica::new(OpeningId::from_random(7));
            let step = peer.create(AuthorId(7), 0, Primitives(primitives), &AllowAll);
            name_given_in(&SealedStep::seal(step.unwrap()))
        };
        assert_eq!(
            given(vec![set("author", "Ana"), set(NAME, "Thesis")]).as_deref(),
            Some("Thesis")
        );
        assert_eq!(given(vec![set("author", "Ana")]), None);
        assert_eq!(given(Vec::new()), None);
    }
}

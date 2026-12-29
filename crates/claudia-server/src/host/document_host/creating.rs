//! Creating a document (Taiga #1046): its creating step, which names it and main (D3055) and holds what the
//! document starts with, whatever its app; and the check, as a document opens, that its file holds the document its folder names.

use claudia_core::replication::{AllowAll, Dot, Key, Primitive, Primitives, Replica, Value};
use claudia_core::storage::{Keeper, SealedStep, Store};

use super::DocumentHost;
use crate::Error;
use crate::program::{DocumentFolder, DocumentId};

/// The register of the document that holds its name (D3097).
const NAME: &str = "name";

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
    /// Creates the document in this document host's empty replica: makes its creating step, of `start`,
    /// which the engine of its app made (D3255), and its name `name`, if that is not empty (D3097), by who is signed in at
    /// `time`, in whole seconds since 1970 (D3055). Its dot is the document's id, as the opening that creates it makes no other dot first (D3110).
    ///
    /// # Errors
    ///
    /// When the replica holds a step already, or the store fails; then no step is made.
    pub fn create(&mut self, time: u64, start: Primitives, name: &str) -> Result<(), Error> {
        let Primitives(mut primitives) = start;
        if !name.is_empty() {
            primitives.push(Primitive::Set {
                register: Key::of_document(NAME),
                value: Some(Value::Text(name.to_owned())),
                replaces: Vec::new(),
            });
        }
        // Only who signed in makes something.
        let user = self.user().ok_or(Error::WrongNameOrPassword)?;
        let replica = self.replica_mut().ok_or(Error::WrongNameOrPassword)?;
        replica
            .create(user, time, Primitives(primitives), &AllowAll)
            .map_err(|error| Error::Document(Box::new(error)))?;
        self.list_steps();
        Ok(())
    }

    /// Whether the document has no step yet and `step` is not the creating step its folder names: kept first, it would have the
    /// document taken for another at the next start.
    pub(super) fn is_empty_and_not_begun_by(&self, step: Dot) -> bool {
        self.keeper().first_step().is_none() && self.folder.id().is_some_and(|id| id.creating_step() != step)
    }

    /// What the document is called, on main (D3097); `None` when it has no name. Never log it (coding standards §6).
    pub(crate) fn document_name(&self) -> Option<&str> {
        name_in(self.replica()?)
    }
}

/// What the document in `replica` is called, on main (D3097); `None` when it has no name.
pub(super) fn name_in<S: Store>(replica: &Replica<S>) -> Option<&str> {
    match replica.content().registers().value(&Key::of_document(NAME)) {
        Some(Value::Text(name)) => Some(name),
        _ => None,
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

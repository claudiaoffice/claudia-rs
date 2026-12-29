//! The document as the document host has it (D3188, D3267): locked, when only its keeper is there, or unlocked for who is signed
//! in, when a replica reads it.

use claudia_core::replication::{Dot, Replica};
use claudia_core::storage::{Keeper, Store};

use super::DocumentHost;
use super::signing_in::SignedIn;

/// A document, locked or not.
#[derive(Debug)]
pub(super) enum Document<S> {
    /// Nobody is signed in: what comes is kept unread.
    Locked(Box<Keeper<S>>),
    /// Somebody is, with the replica that reads it, in which the keeper is.
    Unlocked(Box<SignedIn<S>>),
    /// Within one call, as it becomes the one or the other.
    Changing,
}

#[expect(
    clippy::unreachable,
    reason = "no call leaves a document changing; one that panicked in between takes its document host with it"
)]
impl<S: Store> Document<S> {
    /// The document, to be put back in the same call.
    pub(super) fn take(&mut self) -> Self {
        std::mem::replace(self, Self::Changing)
    }

    /// Its keeper alone: what was read is dropped.
    pub(super) fn into_keeper(self) -> Keeper<S> {
        match self {
            Self::Locked(keeper) => *keeper,
            Self::Unlocked(signed_in) => signed_in.replica.into_keeper(),
            Self::Changing => unreachable!("a document is locked or not"),
        }
    }

    pub(super) fn keeper(&self) -> &Keeper<S> {
        match self {
            Self::Locked(keeper) => keeper,
            Self::Unlocked(signed_in) => signed_in.replica.keeper(),
            Self::Changing => unreachable!("a document is locked or not"),
        }
    }

    fn keeper_mut(&mut self) -> &mut Keeper<S> {
        match self {
            Self::Locked(keeper) => keeper,
            Self::Unlocked(signed_in) => signed_in.replica.keeper_mut(),
            Self::Changing => unreachable!("a document is locked or not"),
        }
    }
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// What keeps the document, whether or not somebody is signed in.
    pub(super) fn keeper(&self) -> &Keeper<S> {
        self.document.keeper()
    }

    /// The keeper, to keep something that is no step and no lock entry, or to drop what waits.
    pub(super) fn keeper_mut(&mut self) -> &mut Keeper<S> {
        self.document.keeper_mut()
    }

    /// The document's store.
    pub(super) fn store(&self) -> &S {
        self.keeper().store()
    }

    /// Who is signed in, and what is there for them alone; `None` while the document is locked.
    pub(super) fn signed_in(&self) -> Option<&SignedIn<S>> {
        match &self.document {
            Document::Unlocked(signed_in) => Some(signed_in),
            Document::Locked(_) | Document::Changing => None,
        }
    }

    /// As [`signed_in`](Self::signed_in), to change.
    pub(super) fn signed_in_mut(&mut self) -> Option<&mut SignedIn<S>> {
        match &mut self.document {
            Document::Unlocked(signed_in) => Some(signed_in),
            Document::Locked(_) | Document::Changing => None,
        }
    }

    /// The replica that reads the document; `None` while it is locked.
    pub(super) fn replica(&self) -> Option<&Replica<S>> {
        self.signed_in().map(|signed_in| &signed_in.replica)
    }

    /// As [`replica`](Self::replica), to change.
    pub(super) fn replica_mut(&mut self) -> Option<&mut Replica<S>> {
        self.signed_in_mut().map(|signed_in| &mut signed_in.replica)
    }

    /// The document's creating step, which names main; `None` while it is locked, or before the step is here.
    pub(super) fn main(&self) -> Option<Dot> {
        self.replica()?.history().creating_step()
    }
}

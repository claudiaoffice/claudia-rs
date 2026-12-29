//! What a keeper can check without reading a document (D3196, D3274): who opened a replica, that an opening made a step or lock
//! entry, and that each names the one before it. The kernel knows no cryptography: it asks [`Checks`], which the program fulfils.

use super::{SealedLock, SealedStep, UnsealError};
use crate::replication::{Dot, OpeningId, Primitives, Step};

/// The hash by which the next step or lock entry of an opening names the one before it.
pub type EntryHash = [u8; 32];

/// The record of an opening as storage and peers hold it: its id, in the clear so that it can be found, and its sealed bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedOpening {
    /// The opening.
    pub id: OpeningId,
    /// The record.
    pub bytes: Vec<u8>,
}

/// What of an opening is read as not here: it was changed, or doesn't follow what is before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TakeBack {
    /// The opening.
    pub opening: OpeningId,
    /// Whether its record is not.
    pub record: bool,
    /// The counter of its first step that is not; `None` when all are here.
    pub step: Option<u64>,
    /// The counter of its first lock entry that is not; `None` when all are here.
    pub lock: Option<u64>,
}

impl TakeBack {
    /// Whether the step `id` is not here.
    #[must_use]
    pub fn names_step(&self, id: Dot) -> bool {
        id.opening == self.opening && self.step.is_some_and(|first| id.counter >= first)
    }

    /// Whether the lock entry `id` is not here.
    #[must_use]
    pub fn names_lock(&self, id: Dot) -> bool {
        id.opening == self.opening && self.lock.is_some_and(|first| id.counter >= first)
    }

    /// Whether the record of `opening` is not here.
    #[must_use]
    pub fn names_record(&self, opening: OpeningId) -> bool {
        self.record && opening == self.opening
    }
}

/// What everybody can read of an opening's record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningMark {
    /// The key that checks what the opening signed.
    pub key: Vec<u8>,
    /// What its first step and its first lock entry name as the one before them.
    pub hash: EntryHash,
}

/// What stands on a step or lock entry, and all a keeper may know of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Envelope {
    /// Its id: a step's first dot.
    pub id: Dot,
    /// Its last dot; a lock entry has only one.
    pub last: Dot,
    /// The hash of the one before it in its opening.
    pub previous: EntryHash,
    /// Its own hash.
    pub hash: EntryHash,
}

impl Envelope {
    /// What stands on `step` in the clear, where nothing is hashed.
    pub(crate) fn of_step(step: &Step<Primitives>) -> Self {
        Self::plain(step.id, step.last())
    }

    /// What stands on the lock entry `id` in the clear, where nothing is hashed.
    pub(crate) fn of_lock(id: Dot) -> Self {
        Self::plain(id, id)
    }

    fn plain(id: Dot, last: Dot) -> Self {
        let no_hash = EntryHash::default();
        Self {
            id,
            last,
            previous: no_hash,
            hash: no_hash,
        }
    }
}

/// Reads what stands in the clear, and checks signatures.
pub trait Checks: std::fmt::Debug + Send + Sync {
    /// What stands on the opening's record `record`; `None` when it is none, or its opening didn't sign it.
    fn opening(&self, record: &SealedOpening) -> Option<OpeningMark>;

    /// What is known of `opening` without a record: nothing, unless nothing is signed.
    fn without_record(&self, _opening: OpeningId) -> Option<OpeningMark> {
        None
    }

    /// What stands on `sealed`, not checked by its signature.
    ///
    /// # Errors
    ///
    /// When it is no step.
    fn step(&self, sealed: &SealedStep) -> Result<Envelope, UnsealError>;

    /// What stands on `sealed`, not checked by its signature.
    ///
    /// # Errors
    ///
    /// When it is no lock entry.
    fn lock(&self, sealed: &SealedLock) -> Result<Envelope, UnsealError>;

    /// Whether the opening with `mark` signed `sealed`.
    fn is_step_signed(&self, sealed: &SealedStep, mark: &OpeningMark) -> bool;

    /// Whether the opening with `mark` signed `sealed`.
    fn is_lock_signed(&self, sealed: &SealedLock, mark: &OpeningMark) -> bool;
}

/// Nothing is sealed or signed, as in tests of what a replica does: no opening has a record, and everything fits.
#[derive(Debug, Clone, Copy, Default)]
pub struct Plain;

impl Checks for Plain {
    fn opening(&self, _: &SealedOpening) -> Option<OpeningMark> {
        None
    }

    fn without_record(&self, _: OpeningId) -> Option<OpeningMark> {
        Some(OpeningMark {
            key: Vec::new(),
            hash: EntryHash::default(),
        })
    }

    fn step(&self, sealed: &SealedStep) -> Result<Envelope, UnsealError> {
        sealed.unseal().map(|step| Envelope::of_step(&step))
    }

    /// Of a lock entry only its id is read.
    fn lock(&self, sealed: &SealedLock) -> Result<Envelope, UnsealError> {
        Ok(Envelope::of_lock(sealed.id))
    }

    fn is_step_signed(&self, _: &SealedStep, _: &OpeningMark) -> bool {
        true
    }

    fn is_lock_signed(&self, _: &SealedLock, _: &OpeningMark) -> bool {
        true
    }
}

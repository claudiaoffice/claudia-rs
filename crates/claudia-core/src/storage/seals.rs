//! Reading and making what is sealed (D3196, D3274), for a replica somebody unlocked. The kernel knows no cryptography: it asks
//! [`Seals`], which the program fulfils.

use super::{EntryHash, SealedLock, SealedOpening, SealedStep};
use crate::replication::{LockEntry, Primitives, Step};

/// What is sealed, for who unlocked the document: it opens what the openings made whose records it has judged, and seals what this
/// opening makes. Once it has judged more, the replica is told
/// ([`Replica::openings_judged`](crate::replication::Replica::openings_judged)).
pub trait Seals: std::fmt::Debug + Send + Sync {
    /// The record of this opening, which is kept before the first thing it makes.
    ///
    /// # Errors
    ///
    /// When it can't be sealed.
    fn opening_record(&self) -> Result<SealedOpening, NotSealed>;

    /// `step`, made by this opening after what has the hash `previous`.
    ///
    /// # Errors
    ///
    /// When it can't be sealed.
    fn step(&self, step: &Step<Primitives>, previous: EntryHash) -> Result<SealedStep, NotSealed>;

    /// `entry`, made by this opening after what has the hash `previous`.
    ///
    /// # Errors
    ///
    /// When it can't be sealed.
    fn lock(&self, entry: &LockEntry, previous: EntryHash) -> Result<SealedLock, NotSealed>;

    /// The step in `sealed`, whose signature was checked.
    fn open_step(&self, sealed: &SealedStep) -> Opened<Step<Primitives>>;

    /// The claim or release in `sealed`, whose signature was checked.
    fn open_lock(&self, sealed: &SealedLock) -> Opened<LockEntry>;

    /// `typing`, what is unfinished as it is saved, for who is signed in alone.
    ///
    /// # Errors
    ///
    /// When it can't be sealed.
    fn unfinished(&self, typing: &[u8]) -> Result<Vec<u8>, NotSealed>;

    /// What [`unfinished`](Self::unfinished) sealed; `None` when the keys of who is signed in don't open it.
    fn open_unfinished(&self, sealed: &[u8]) -> Option<Vec<u8>>;
}

/// What came of opening something sealed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opened<T> {
    /// What it holds.
    Read(T),
    /// Nothing yet: who made it is not known, as a people record is still on its way.
    Waits,
    /// Nothing, whatever still comes.
    Never,
}

/// Something made could not be sealed: the system gave no random numbers, or who is signed in has no keys to write with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotSealed;

impl std::fmt::Display for NotSealed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "it could not be sealed")
    }
}

impl std::error::Error for NotSealed {}

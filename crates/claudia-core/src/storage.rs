//! Storage behind a trait (D3035, D3050): what a replica keeps of its document, so that it can be opened again. The
//! kernel does no I/O; it defines what a store does and keeps one in memory. Stores that write files live in the
//! crates above it.
//!
//! A store holds sealed steps (D3025), appended in the order a replica delivers them, and content-addressed blobs.
//! Lock claims, snapshots with their undo units, the saved working copies of lock sessions and redaction come with
//! the tasks that make what they hold.

mod memory;
mod sealed;

pub use memory::MemoryStore;
pub use sealed::{STEP_FORMAT, SealedStep, UnsealError};

use crate::replication::{Dot, VersionVector};

/// Where a replica keeps its document. A step is appended before anyone is told of it: when `append` returns, the
/// step is durable. Steps come back in the order they were appended, which is an order in which each step follows its
/// parents, so that a history can be replayed from them.
pub trait Store {
    /// Why the store failed.
    type Error: std::error::Error;

    /// Keeps `step` after the steps appended before it. Its id is not in the store yet. When it returns an error, the
    /// step is not in the store: a later append takes its place.
    ///
    /// # Errors
    ///
    /// When the step could not be kept durably.
    fn append(&mut self, step: SealedStep) -> Result<(), Self::Error>;

    /// The step whose id is `id`, if it is here.
    ///
    /// # Errors
    ///
    /// When the store could not be read.
    fn step(&self, id: Dot) -> Result<Option<SealedStep>, Self::Error>;

    /// Every step here that `version_vector` does not contain, in the order they were appended: what a replica at
    /// that version vector is missing. With an empty version vector, every step.
    ///
    /// # Errors
    ///
    /// When the store could not be read.
    fn missing_from(&self, version_vector: &VersionVector) -> Result<Vec<SealedStep>, Self::Error>;

    /// Keeps `bytes` under `address`, durably. A blob already at `address` stays as it is: the address names its
    /// content.
    ///
    /// # Errors
    ///
    /// When the blob could not be kept durably.
    fn put_blob(&mut self, address: BlobAddress, bytes: &[u8]) -> Result<(), Self::Error>;

    /// The blob at `address`, if it is here.
    ///
    /// # Errors
    ///
    /// When the store could not be read.
    fn blob(&self, address: &BlobAddress) -> Result<Option<Vec<u8>>, Self::Error>;
}

/// The address of a blob, such as a picture: a 256-bit hash of its sealed bytes. The caller computes it; hashing is
/// cryptography's (D3054), and a store takes the address as given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlobAddress(pub [u8; 32]);

//! Storage behind a trait (D3035, D3050): what a replica keeps of its document, so that it can be opened again. The
//! kernel does no I/O; it defines what a store does and keeps one in memory. Stores that write files live in the
//! crates above it.
//!
//! A store holds sealed steps (D3025), appended in the order a replica delivers them, content-addressed blobs, the
//! lock stream with how far its pruned entries went (D3032), the document's people records and key slots (D3203), and the
//! saved lock session (D3028).
//! Snapshots with their undo units and redaction come with the tasks that make what they hold.

mod checks;
mod cover;
mod keeper;
mod limits;
mod memory;
mod people;
mod sealed;
mod seals;

pub use checks::{Checks, EntryHash, Envelope, OpeningMark, Plain, SealedOpening, TakeBack};
pub use cover::CoverLine;
pub use keeper::{Checked, Gone, KeepError, Keeper, TakenBack};
pub use limits::{DROPPED_LIMIT, OverLimit, PARENTS_LIMIT, SEALED_LIMIT};
pub use memory::MemoryStore;
pub use people::{
    DroppedForGood, DroppedKeySlot, EpochKeysHash, KeptPeople, KeySlotHash, PeopleRecordId, SealedEpochKeys,
    SealedKeySlot, SealedPeopleRecord, SealedRecordHash, SpentCode, ToForget, WhySpent,
};
pub use sealed::{SEALED_SESSION_FORMAT, SESSION_FORMAT, STEP_FORMAT, SealedLock, SealedStep, UnsealError};
pub(crate) use sealed::{after_format, seal, seal_in, unseal, unseal_in};
pub use seals::{NotSealed, Opened, Seals};

use crate::replication::{AuthorId, Dot, OpeningId, VersionVector};

/// Where a replica keeps its document. A step is appended before anyone is told of it: when `append` returns, the
/// step is durable. Steps come back in the order they were appended, in which each follows the one before it in its opening,
/// but not always every step it was made after (D3265).
pub trait Store {
    /// Why the store failed.
    type Error: std::error::Error;

    /// Keeps `step` after the steps appended before it. Its id is not in the store yet. When it returns an error, the
    /// step is not in the store: a later append takes its place. A store that cannot be sure of that, such as a file
    /// whose flush failed, refuses every write after it until it is opened again: the replica gives the failed step's
    /// id to its next step (D3050), and two steps with one id would make the store unreadable.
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

    /// Keeps the record of an opening whose id is not in the store yet, and was not dropped for good, durably, as `append` keeps a step.
    ///
    /// # Errors
    ///
    /// When the record could not be kept durably.
    fn add_opening(&mut self, record: SealedOpening) -> Result<(), Self::Error>;

    /// The record of `opening`, if it is here.
    ///
    /// # Errors
    ///
    /// When the store could not be read.
    fn opening(&self, opening: OpeningId) -> Result<Option<SealedOpening>, Self::Error>;

    /// The records of openings here, in the order they were added.
    ///
    /// # Errors
    ///
    /// When the store could not be read.
    fn openings(&self) -> Result<Vec<SealedOpening>, Self::Error>;

    /// Forgets what `back` names of an opening. Others can take its place: a file was changed, and other devices send again what was there
    /// (D3274).
    ///
    /// # Errors
    ///
    /// When the store could not be written; then it is as it was.
    fn take_back(&mut self, back: &TakeBack) -> Result<(), Self::Error>;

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

    /// Keeps the lock claim or release `entry` after those appended before it (D3032), as `append` keeps a step: when
    /// it returns, the entry is durable; when it fails, the entry is not here, or the store refuses every write after
    /// it until it is opened again.
    ///
    /// # Errors
    ///
    /// When the entry could not be kept durably.
    fn append_lock(&mut self, entry: SealedLock) -> Result<(), Self::Error>;

    /// Every lock entry here, in the order appended, pruned ones left out.
    ///
    /// # Errors
    ///
    /// When the store could not be read.
    fn locks(&self) -> Result<Vec<SealedLock>, Self::Error>;

    /// The lock entry whose id is `id`, if it is here and not pruned.
    ///
    /// # Errors
    ///
    /// When the store could not be read.
    fn lock(&self, id: Dot) -> Result<Option<SealedLock>, Self::Error>;

    /// Forgets the lock entries `pruned` and keeps `floor`, sealed bytes of how far the lock stream went, in place of
    /// the floor kept before (D3032). Either both happen or neither does.
    ///
    /// # Errors
    ///
    /// When the store could not be written; then it is as it was.
    fn prune_locks(&mut self, pruned: &[Dot], floor: &[u8]) -> Result<(), Self::Error>;

    /// The floor the last prune kept, if any.
    ///
    /// # Errors
    ///
    /// When the store could not be read.
    fn lock_floor(&self) -> Result<Option<Vec<u8>>, Self::Error>;

    /// Keeps the line `keys` with an epoch's keys, durably, and says whether it is new: one here already is passed over.
    ///
    /// # Errors
    ///
    /// When the line could not be kept durably.
    fn add_epoch_keys(&mut self, keys: SealedEpochKeys) -> Result<bool, Self::Error>;

    /// Forgets what `forgotten` names of the document's people, of what is here. It may come again.
    ///
    /// # Errors
    ///
    /// When the store could not be written; then it is as it was.
    fn forget_people(&mut self, forgotten: &ToForget) -> Result<(), Self::Error>;

    /// Keeps the people record `record` after those kept before, durably, and says whether it is new: one whose hash is
    /// here already is passed over, and so is one that was dropped. The store judges nothing (D3203).
    ///
    /// # Errors
    ///
    /// When the record could not be kept durably.
    fn add_people_record(&mut self, record: SealedPeopleRecord) -> Result<bool, Self::Error>;

    /// Keeps the key slot `slot`, durably, and says whether it is new: one here already is passed over, and so is one
    /// that was dropped, as a device that has not heard of it goes on sending it.
    ///
    /// # Errors
    ///
    /// When the slot could not be kept durably.
    fn add_key_slot(&mut self, slot: SealedKeySlot) -> Result<bool, Self::Error>;

    /// Forgets the key slots `dropped`, for good: none of them is kept again, whether it was here or not.
    ///
    /// # Errors
    ///
    /// When the store could not be written; then it is as it was.
    fn drop_key_slots(&mut self, dropped: &[DroppedKeySlot]) -> Result<(), Self::Error>;

    /// Drops openings, with their steps and lock entries, and people records, for good (D3320), whether they were here or not. Once more
    /// than [`DROPPED_LIMIT`] are remembered, what was dropped longest ago is forgotten, all that was dropped together at once.
    ///
    /// # Errors
    ///
    /// When the store could not be written; then it is as it was.
    fn drop_for_good(&mut self, dropped: &[DroppedForGood]) -> Result<(), Self::Error>;

    /// What was dropped for good, the oldest first.
    ///
    /// # Errors
    ///
    /// When the store could not be read.
    fn dropped(&self) -> Result<Vec<DroppedForGood>, Self::Error>;

    /// Keeps `cover` as the line everybody can read, in place of the one before.
    ///
    /// # Errors
    ///
    /// When the store could not be written; then the one before stays.
    fn set_cover(&mut self, cover: &CoverLine) -> Result<(), Self::Error>;

    /// The line everybody can read, if there is one.
    ///
    /// # Errors
    ///
    /// When the store could not be read.
    fn cover(&self) -> Result<Option<CoverLine>, Self::Error>;

    /// The epochs' keys, people records and key slots here.
    ///
    /// # Errors
    ///
    /// When the store could not be read.
    fn people(&self) -> Result<KeptPeople, Self::Error>;

    /// From now on the saved session is that of `author`: each author who signs in on a device has one of their own, so that
    /// what one left unfinished never becomes another's (D3188). The other authors' stay as they are.
    ///
    /// # Errors
    ///
    /// When the store could not be written; then it is as it was.
    fn use_session_of(&mut self, author: AuthorId) -> Result<(), Self::Error>;

    /// Keeps `sealed`, the device's lock session sealed, in place of the one kept before (D3028).
    ///
    /// # Errors
    ///
    /// When the saved session could not be kept durably; then the one before stays.
    fn save_session(&mut self, sealed: &[u8]) -> Result<(), Self::Error>;

    /// The saved session kept, if a session was live when it was saved last.
    ///
    /// # Errors
    ///
    /// When the store could not be read.
    fn session(&self) -> Result<Option<Vec<u8>>, Self::Error>;

    /// Forgets the saved session, once its session's result and release are kept.
    ///
    /// # Errors
    ///
    /// When the store could not be written.
    fn clear_session(&mut self) -> Result<(), Self::Error>;
}

/// The address of a blob, such as a picture: a 256-bit hash of its sealed bytes. The caller computes it; hashing is
/// cryptography's (D3054), and a store takes the address as given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlobAddress(pub [u8; 32]);

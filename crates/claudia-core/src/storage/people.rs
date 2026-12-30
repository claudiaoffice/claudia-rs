//! What a store keeps of a document's people (D3203): their records, the lines with the epochs' keys and their key slots, as bytes. The kernel
//! reads none of them. Each is named by the SHA-256 of its bytes, which the caller works out, as hashing is cryptography (D3054).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::replication::OpeningId;

/// The id of a people record: the SHA-256 of its signed content, by which later records name it (D3197, D3275).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PeopleRecordId(pub [u8; 32]);

/// The SHA-256 of a people record's bytes as it is sealed, by which it is kept, sent and dropped: whoever can read a record could seal it anew,
/// under the same id (D3275).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SealedRecordHash(pub [u8; 32]);

/// The SHA-256 of the bytes of a line that holds an epoch's keys, sealed for some who may have them, by which the people records
/// name it (D3275).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EpochKeysHash(pub [u8; 32]);

/// The SHA-256 of a key slot's bytes, by which the people records name it (D3194).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct KeySlotHash(pub [u8; 32]);

/// A people record as storage and peers hold it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedPeopleRecord {
    /// The hash of its bytes.
    pub hash: SealedRecordHash,
    /// Its bytes.
    pub bytes: Vec<u8>,
}

/// A line with an epoch's keys as storage and peers hold it (D3275).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedEpochKeys {
    /// Its hash.
    pub hash: EpochKeysHash,
    /// Its bytes.
    pub bytes: Vec<u8>,
}

/// A key slot as storage and peers hold it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedKeySlot {
    /// Its hash.
    pub hash: KeySlotHash,
    /// Its bytes.
    pub bytes: Vec<u8>,
}

/// A key slot dropped for good.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DroppedKeySlot {
    /// Its hash.
    pub hash: KeySlotHash,
    /// The one-time code that opened it, if it was one's.
    pub code: Option<SpentCode>,
}

/// A one-time code that lets nobody in any more. It is kept beside the slot dropped, as a locked document can't read its people records to say
/// why a code opens nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpentCode {
    /// The locator of its slot, which is worth nothing without the code.
    pub locator: [u8; 32],
    /// Why it lets nobody in.
    pub why: WhySpent,
}

/// Why a one-time code lets nobody in any more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WhySpent {
    /// Somebody came in with it.
    Used,
    /// A newer one took its place.
    Replaced,
}

/// What is dropped for good, as nothing that comes later can make it right (D3320).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DroppedForGood {
    /// An opening, with the steps and lock entries it made.
    Opening(OpeningId),
    /// A people record.
    PeopleRecord(SealedRecordHash),
}

/// What a store is to forget of a document's people, by its hashes. All of it may come again.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToForget {
    /// Lines with epochs' keys.
    pub epoch_keys: Vec<EpochKeysHash>,
    /// People records.
    pub records: Vec<SealedRecordHash>,
    /// Key slots.
    pub key_slots: Vec<KeySlotHash>,
}

impl ToForget {
    /// Whether it is nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.epoch_keys.is_empty() && self.records.is_empty() && self.key_slots.is_empty()
    }
}

/// Everything a store keeps of a document's people.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeptPeople {
    /// The lines with the epochs' keys, in the order they came.
    pub epoch_keys: Vec<SealedEpochKeys>,
    /// The people records, in the order they came.
    pub records: Vec<SealedPeopleRecord>,
    /// The key slots, in the order of their hashes, which says nothing of when each came (D3194).
    pub key_slots: Vec<SealedKeySlot>,
    /// The key slots dropped, which never come back, each with the code that opened it.
    pub dropped_key_slots: BTreeMap<KeySlotHash, Option<SpentCode>>,
}

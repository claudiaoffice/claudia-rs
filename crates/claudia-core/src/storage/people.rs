//! What a store keeps of a document's people (D3203): their records and their key slots, as bytes. The kernel reads
//! neither. Each is named by the SHA-256 of its bytes, which the caller works out, as hashing is cryptography (D3054).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// The id of a people record: the SHA-256 of its bytes, by which later records name it (D3197).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PeopleRecordId(pub [u8; 32]);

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
    /// Its id.
    pub id: PeopleRecordId,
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

/// Everything a store keeps of a document's people.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeptPeople {
    /// The people records, in the order they came.
    pub records: Vec<SealedPeopleRecord>,
    /// The key slots, in the order of their hashes, which says nothing of when each came (D3194).
    pub key_slots: Vec<SealedKeySlot>,
    /// The key slots dropped, which never come back.
    pub dropped_key_slots: BTreeSet<KeySlotHash>,
}

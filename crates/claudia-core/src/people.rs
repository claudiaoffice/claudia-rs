//! The people of a document (D3197): what a people record says, and the one list every device works out from the records,
//! whatever order they came in. Pure: whoever calls it has checked each record's signature and worked out its id, as both
//! are cryptography (D3192).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::replication::{AuthorId, Dot};
use crate::storage::{KeySlotHash, PeopleRecordId};

mod list;

pub use list::{People, User};

/// The version of the bytes of a people record.
const VERSION: u8 = 1;

/// The public half of a key pair, as bytes: the kernel only compares them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PublicKey(pub Vec<u8>);

/// The public keys of a user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicKeys {
    /// What their signatures are checked with.
    pub signing: PublicKey,
    /// What keys are sealed to for them, from E18.9 on.
    pub receiving: PublicKey,
}

/// What a user may do with the document (glossary: role).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    /// Everything, the people included.
    Owner,
    /// Change the document.
    Editor,
    /// Only look at it.
    Viewer,
}

/// One change to the people of a document (D3197).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeopleRecord {
    /// The key it is signed with. It stands in the record, so that the signature can be checked without knowing anyone of
    /// the document; whether the key may make this change is for [`People`] to say.
    pub signer: PublicKey,
    /// The records its signer knew that no other of those names: with what they name in turn, all it builds on.
    pub knew: BTreeSet<PeopleRecordId>,
    /// What it changes.
    pub change: PeopleChange,
}

/// What a people record changes. A kind added later goes at the end: a version that doesn't know it can't read the record,
/// keeps it and passes it on, and it changes nothing there. Inviting comes so with Taiga #1214.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PeopleChange {
    /// The document has its first owner: its first record, signed by them. Only this one names the document; every other names
    /// it by its hash.
    Founded {
        /// The document, by its creating step.
        document: Dot,
        /// The first owner's id: the author id of what they write. It is made from their signing key, so that nobody can take
        /// another's (D3205).
        user: AuthorId,
        /// What they are called.
        name: String,
        /// Their keys.
        keys: PublicKeys,
    },
    /// The first owner's key slot. Their first record can't name it, as the slot holds that record's hash.
    KeySlotMade {
        /// The slot.
        key_slot: KeySlotHash,
    },
}

impl std::fmt::Debug for PeopleChange {
    /// Says only which change it is, so that no name reaches a log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Founded { .. } => "Founded",
            Self::KeySlotMade { .. } => "KeySlotMade",
        })
    }
}

impl PeopleRecord {
    /// Its bytes, to be signed.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        // Numbers, strings and bytes in memory always serialise.
        postcard::to_extend(self, vec![VERSION]).unwrap_or_default()
    }

    /// The record of `bytes`; `None` when they are none this version reads.
    #[must_use]
    pub fn of_bytes(bytes: &[u8]) -> Option<Self> {
        let body = bytes.strip_prefix(&[VERSION])?;
        let (record, rest) = postcard::take_from_bytes(body).ok()?;
        rest.is_empty().then_some(record)
    }
}

#[cfg(test)]
mod tests;

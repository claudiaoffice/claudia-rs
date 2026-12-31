//! The people of a document (D3197): what a people record says, and the one list every device works out from the records,
//! whatever order they came in. Pure: whoever calls it has checked each record's signature and worked out its id, as both
//! are cryptography (D3192).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::replication::{AuthorId, Dot, OpeningId};
use crate::storage::{EpochKeysHash, KeySlotHash, PeopleRecordId};

mod came_in;
mod cover;
mod epochs;
mod list;
mod writers;

pub use came_in::{CodeState, InvitationState, InvitedPerson, ToDecide, WhyOut};
pub use cover::{Cover, DEVICES_OF_A_USER, Devices, DocumentApp};
pub use epochs::{Epoch, EpochAccess, EpochForWriting, Epochs, KeyHolders};
pub use list::{People, User};
pub use writers::Writers;

/// The version of the bytes of a people record.
const VERSION: u8 = 3;

/// The public half of a key pair, as bytes: the kernel only compares them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PublicKey(pub Vec<u8>);

/// The public keys of a user, or those made for an invitation.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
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
/// keeps it and passes it on, and it changes nothing there.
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
    /// An owner invites somebody, with a one-time code (D3195, D3208).
    Invited {
        /// What they will be called, for good.
        name: String,
        /// The name as names are compared: two invitations under one are for the same person. It stands here so that every
        /// version of claudia compares alike.
        compared_name: String,
        /// What they may do.
        role: Role,
        /// The user who is there already and gets a new code (D3262). This version makes none, and one it reads changes
        /// nothing.
        user: Option<AuthorId>,
        /// Keys made for this invitation, which its slot holds.
        keys: PublicKeys,
        /// The slot their name and the code open.
        key_slot: KeySlotHash,
        /// That slot's locator, so that a used or replaced code is told from a mistyped one, also once the slot is gone.
        locator: [u8; 32],
        /// The invitations it takes the place of, as when a code got lost.
        replaces: BTreeSet<PeopleRecordId>,
        /// The epochs whose keys the code opens, each with the line that holds its entry: so everybody knows what whoever uses
        /// it can read.
        opens: BTreeMap<PeopleRecordId, EpochKeysHash>,
    },
    /// Somebody came in with the code: signed with the invitation's key.
    Accepted {
        /// The invitation.
        invitation: PeopleRecordId,
        /// Their id, made from their signing key (D3205).
        user: AuthorId,
        /// Their own keys.
        keys: PublicKeys,
        /// Their own slot.
        key_slot: KeySlotHash,
        /// The invitation's id, signed with their own key: so nobody comes in with the keys of somebody else.
        proof: Vec<u8>,
        /// The lines with the entries for the secret in their slot.
        own_entries: BTreeSet<EpochKeysHash>,
    },
    /// An owner's device confirms who accepted: from now on what they wrote counts everywhere.
    Confirmed {
        /// The invitation.
        invitation: PeopleRecordId,
        /// Who accepted it, by their record.
        acceptance: PeopleRecordId,
        /// How far the claims and releases they made before don't count, for each opening of theirs: a claim nobody knew to
        /// respect would otherwise hide what others wrote since.
        locks_until: BTreeMap<OpeningId, u64>,
    },
    /// Nobody comes in by these invitations, as an owner's device saw that the code was used twice.
    Voided {
        /// The invitations.
        invitations: BTreeSet<PeopleRecordId>,
    },
    /// An epoch begins, named by this record's id (D3193). Its keys are sealed for exactly those who count by the records this
    /// one builds on (D3264).
    EpochBegun {
        /// The epochs whose keys its own keys open: those its maker had the keys of, and no other of them follows.
        follows: BTreeSet<PeopleRecordId>,
        /// The hashes of its keys, for the parts people, view, steps and chat.
        key_hashes: [[u8; 32]; 4],
        /// The hash of its access key, by which devices find the document while the epoch lasts (D3187).
        access_key_hash: [u8; 32],
        /// The keys themselves, sealed for those who are to have them. Named here, so that nobody can pass off others as these.
        keys: EpochKeysHash,
        /// What the entries there are marked with, so that everybody finds theirs.
        marks: [u8; 32],
    },
    /// The keys of an epoch are now also sealed for those who count by the records this one builds on, and lacked them (D3264).
    EpochShared {
        /// The epoch.
        epoch: PeopleRecordId,
        /// The keys, sealed for them.
        keys: EpochKeysHash,
        /// As in [`EpochBegun`](Self::EpochBegun).
        marks: [u8; 32],
    },
    /// What the document is called and what is said about it, by somebody who may edit (D3277). What everybody can read of it stands
    /// outside, and is made from this.
    CoverSet {
        /// The cover.
        cover: Cover,
        /// The covers its maker knew, by the records that set them, of which none replaces another.
        replaces: BTreeSet<PeopleRecordId>,
    },
    /// A user signed in on a device for the first time, so that it gets the access keys of later epochs, also while the document is
    /// locked there (D3187).
    DeviceNamed {
        /// The device's id.
        device: [u8; 32],
        /// What it receives keys with.
        receiving: PublicKey,
    },
}

impl std::fmt::Debug for PeopleChange {
    /// Says only which change it is, so that no name reaches a log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Founded { .. } => "Founded",
            Self::KeySlotMade { .. } => "KeySlotMade",
            Self::Invited { .. } => "Invited",
            Self::Accepted { .. } => "Accepted",
            Self::Confirmed { .. } => "Confirmed",
            Self::Voided { .. } => "Voided",
            Self::EpochBegun { .. } => "EpochBegun",
            Self::EpochShared { .. } => "EpochShared",
            Self::CoverSet { .. } => "CoverSet",
            Self::DeviceNamed { .. } => "DeviceNamed",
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

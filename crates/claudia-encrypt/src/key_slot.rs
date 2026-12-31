//! The key slot (D3194, D3201): one user's way into a document, opened by their name and password, or by a name and a
//! one-time code, both alike. Every slot has the same length, and nothing in the clear says whose it is.
//!
//! Its bytes: the version, 1; Argon2id's cost; the locator, by which name and secret find it; then, sealed, what it
//! holds, all of a fixed length.

use zeroize::Zeroizing;

use crate::hash::{derive_into, derive_key, sha256_of};
use crate::name_and_secret::joined;
use crate::password_hash::{self, PasswordCost};
use crate::sealing::{self, NONCE, TAG};
use crate::{Error, PRIVATE_KEY, ReceivingKeyPair, SigningKeyPair, random};

/// The version of the methods that make a slot (D3192).
const VERSION: u8 = 1;

/// How many bytes stand in the clear before a slot's locator: its version and its cost.
const COST_END: usize = 1 + PasswordCost::BYTES;

/// How many bytes stand in the clear: with the locator.
const CLEAR: usize = COST_END + 32;

/// How many bytes a slot holds: the user's id, three private keys, a secret and a hash.
const CONTENT: usize = 8 + 3 * PRIVATE_KEY + 32 + 32;

/// What stands in a slot in place of a private key that its user has not.
const NO_KEY: [u8; PRIVATE_KEY] = [0; PRIVATE_KEY];

/// How many bytes every key slot has.
pub const KEY_SLOT: usize = CLEAR + NONCE + CONTENT + TAG;

/// Unused slots bring the number of slots up to a multiple of this (D3194).
const SLOTS_TOGETHER: usize = 8;

/// At how many other costs than version 1's a secret is tried: anybody can add slots, each with a cost of its own.
const OTHER_COSTS_TRIED: usize = 3;

/// What a key slot holds (D3194).
#[derive(Debug)]
pub struct KeySlotContent {
    /// The user's id in the document: the author id of what they write.
    pub user: u64,
    /// The pair the user signs with.
    pub signing: SigningKeyPair,
    /// The pair the user receives keys with.
    pub receiving: ReceivingKeyPair,
    /// The pair of the invitation they came in by: until they are confirmed, an epoch is sealed for that one (D3260).
    pub invitation_receiving: Option<ReceivingKeyPair>,
    /// What the user's own key records are sealed with, from E18.9 on.
    pub key_records_secret: Secret,
    /// The hash of the document's first people record, so that nobody slips in another document with the same id.
    pub first_people_record: [u8; 32],
}

/// A secret of 32 bytes, wiped from memory when it is dropped, and never shown.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(Zeroizing<[u8; 32]>);

impl Secret {
    /// The secret of these bytes.
    #[must_use]
    pub fn new(bytes: [u8; 32]) -> Self {
        Self(Zeroizing::new(bytes))
    }

    /// A new secret of random bytes.
    pub(crate) fn draw() -> Result<Self, Error> {
        let mut bytes = Zeroizing::new([0; 32]);
        random::fill(bytes.as_mut())?;
        Ok(Self(bytes))
    }

    /// A copy of `bytes`, which are the caller's to wipe.
    pub(crate) fn copy_of(bytes: &[u8; 32]) -> Self {
        let mut copy = Zeroizing::new([0; 32]);
        copy.copy_from_slice(bytes);
        Self(copy)
    }

    /// Its bytes. Never log them (coding standards §6).
    #[must_use]
    pub fn bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl From<Zeroizing<[u8; 32]>> for Secret {
    fn from(bytes: Zeroizing<[u8; 32]>) -> Self {
        Self(bytes)
    }
}

impl std::fmt::Debug for Secret {
    /// Leaves the secret out, so that it reaches no log (coding standards §6).
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Secret").finish_non_exhaustive()
    }
}

/// The salt of a document, by which the same name and password give other keys in every document. It is made from the
/// document's id, the same in every copy, so that nobody can change it and it needs no place of its own (D3201).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentSalt([u8; 32]);

impl DocumentSalt {
    /// The salt of the document whose id is `document`, in the bytes its id is written with.
    #[must_use]
    pub fn of_document(document: &[u8]) -> Self {
        let length = (document.len() as u64).to_be_bytes();
        Self(sha256_of(&[b"claudia 1 document salt\0", &length, document]))
    }
}

/// What a name and a secret make at one cost: it finds, opens and makes the slot of the two.
#[derive(Debug)]
pub struct KeySlotKey {
    cost: PasswordCost,
    locator: [u8; 32],
    sealing: Secret,
}

impl KeySlotKey {
    /// What `name` and `secret`, a password or a one-time code, make in the document of `salt` at `cost`. Slow on
    /// purpose, about half a second, and of much memory: run it where it holds up nothing else (coding standards §14).
    ///
    /// # Errors
    ///
    /// When there is not enough memory.
    pub fn derive(salt: DocumentSalt, name: &str, secret: &str, cost: PasswordCost) -> Result<Self, Error> {
        let hash = password_hash::hash(&joined(name, secret), &salt.0, cost)?;
        Ok(Self::of_hash(&hash, cost))
    }

    /// What a recovery key makes in the document of `salt`. It needs no Argon2id, as nobody can guess it: its slot names no
    /// cost, at which no name and password is ever tried.
    pub(crate) fn of_recovery_key(recovery_key: &Secret, salt: DocumentSalt) -> Self {
        let hash = derive_key(recovery_key.bytes(), &[b"claudia 1 recovery key\0", &salt.0]);
        Self::of_hash(&hash, PasswordCost::NONE)
    }

    fn of_hash(hash: &[u8; 32], cost: PasswordCost) -> Self {
        Self {
            cost,
            locator: *derive_key(hash, &[b"claudia 1 key slot locator"]),
            sealing: Secret(derive_key(hash, &[b"claudia 1 key slot sealing"])),
        }
    }

    /// The first of `slots` that opens: its place, and what it holds. Several may stand under one locator, as somebody
    /// could add junk under Ana's (D3194).
    pub(crate) fn open_one_of(&self, slots: &[impl AsRef<[u8]>]) -> Option<(usize, KeySlotContent)> {
        (0..)
            .zip(slots)
            .find_map(|(at, slot)| Some((at, self.open(slot.as_ref())?)))
    }

    /// Every one of `slots` that opens: its place, and what it holds.
    fn open_all_of(&self, slots: &[impl AsRef<[u8]>]) -> Vec<(usize, KeySlotContent)> {
        let opened = (0..).zip(slots);
        opened
            .filter_map(|(at, slot)| Some((at, self.open(slot.as_ref())?)))
            .collect()
    }

    /// Where the slot of the name and the secret is: an invitation's people record keeps it, so that a code used or
    /// replaced is told from one mistyped, also once the slot is gone.
    #[must_use]
    pub fn locator(&self) -> [u8; 32] {
        self.locator
    }

    /// A new slot that opens by the name and the secret, and holds `content`.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn seal(&self, content: &KeySlotContent) -> Result<Vec<u8>, Error> {
        let mut held = Zeroizing::new(Vec::with_capacity(CONTENT));
        held.extend_from_slice(&content.user.to_be_bytes());
        held.extend_from_slice(content.signing.private()?.as_ref());
        held.extend_from_slice(content.receiving.private().as_ref());
        // Zeros are no private key, so they say that there is none.
        let invitations = content.invitation_receiving.as_ref().map(ReceivingKeyPair::private);
        held.extend_from_slice(invitations.as_deref().unwrap_or(&NO_KEY));
        held.extend_from_slice(content.key_records_secret.bytes());
        held.extend_from_slice(&content.first_people_record);
        let clear = [&clear_before_locator(self.cost)[..], &self.locator].concat();
        let sealed = sealing::seal(self.sealing.bytes(), &clear, &held)?;
        Ok([clear, sealed].concat())
    }

    /// What the slot `slot` holds; `None` when it is not one the name and the secret open.
    #[must_use]
    pub fn open(&self, slot: &[u8]) -> Option<KeySlotContent> {
        let (clear, sealed) = slot.split_at_checked(CLEAR)?;
        if clear[COST_END..] != self.locator {
            return None;
        }
        let held = sealing::open(self.sealing.bytes(), clear, sealed)?;
        let (user, held) = held.split_first_chunk()?;
        let (signing, held) = held.split_first_chunk()?;
        let (receiving, held) = held.split_first_chunk()?;
        let (invitations, held) = held.split_first_chunk()?;
        let (key_records_secret, first_people_record) = held.split_first_chunk()?;
        Some(KeySlotContent {
            user: u64::from_be_bytes(*user),
            signing: SigningKeyPair::of_private(signing).ok()?,
            receiving: ReceivingKeyPair::of_private(receiving).ok()?,
            invitation_receiving: match invitations {
                &NO_KEY => None,
                private => Some(ReceivingKeyPair::of_private(private).ok()?),
            },
            key_records_secret: Secret::new(*key_records_secret),
            first_people_record: first_people_record.try_into().ok()?,
        })
    }
}

/// What trying a name and a secret on a document's slots gave.
#[derive(Debug)]
pub enum KeySlotTry {
    /// They opened these.
    Opened {
        /// The place of each among the slots given, and what it holds: one at least. More than one is somebody's who chose the
        /// same password again, as with a new one-time code (D3195), and which of them still counts is not known here.
        slots: Vec<(usize, KeySlotContent)>,
        /// What the name and the secret make, which seals the next slot of the two without the wait.
        key: KeySlotKey,
    },
    /// They open none: a wrong name and a wrong password look the same.
    NoneOpened {
        /// The locators the two would have, to compare with those that invitations keep.
        locators: Vec<[u8; 32]>,
    },
}

/// Tries `name` and `secret` on `slots`, the key slots of the document of `salt`: once for each cost they name, version
/// 1's first, and at most three others. Slots that are none, or ask for a cost this build does not take, are passed
/// over, as any device could have added them. As slow as [`KeySlotKey::derive`].
///
/// # Errors
///
/// When there is not enough memory.
pub fn open_key_slot(
    slots: &[impl AsRef<[u8]>],
    salt: DocumentSalt,
    name: &str,
    secret: &str,
) -> Result<KeySlotTry, Error> {
    let mut locators = Vec::new();
    for cost in costs_to_try(slots) {
        let key = KeySlotKey::derive(salt, name, secret, cost)?;
        let opened = key.open_all_of(slots);
        if !opened.is_empty() {
            return Ok(KeySlotTry::Opened { slots: opened, key });
        }
        locators.push(key.locator);
    }
    Ok(KeySlotTry::NoneOpened { locators })
}

/// The costs `slots` name, version 1's first, then the least of the others.
fn costs_to_try(slots: &[impl AsRef<[u8]>]) -> Vec<PasswordCost> {
    let named: std::collections::BTreeSet<PasswordCost> =
        slots.iter().filter_map(|slot| cost_of(slot.as_ref())).collect();
    let own = named.get(&PasswordCost::VERSION_1).copied();
    let others = named.into_iter().filter(|&cost| cost != PasswordCost::VERSION_1);
    own.into_iter().chain(others.take(OTHER_COSTS_TRIED)).collect()
}

/// The cost `slot` names; `None` when it is no slot of version 1, or this build does not take the cost.
#[must_use]
pub fn cost_of(slot: &[u8]) -> Option<PasswordCost> {
    if slot.len() != KEY_SLOT || slot[0] != VERSION {
        return None;
    }
    PasswordCost::of_bytes(slot[1..].first_chunk()?)
}

/// What stands in the clear before a slot's locator.
fn clear_before_locator(cost: PasswordCost) -> [u8; COST_END] {
    let mut clear = [VERSION; COST_END];
    clear[1..].copy_from_slice(&cost.to_bytes());
    clear
}

/// How many unused slots a document with `used` slots in use has, which bring their number up to a multiple of 8 (D3194).
#[must_use]
pub fn unused_beside(used: usize) -> usize {
    used.next_multiple_of(SLOTS_TOGETHER) - used
}

/// The unused slots of a new document with `used` slots in use: see [`unused_key_slot`].
#[must_use]
pub fn unused_key_slots(secret: &Secret, cost: PasswordCost, used: usize) -> Vec<Vec<u8>> {
    (0..unused_beside(used) as u64)
        .map(|number| unused_key_slot(secret, cost, number))
        .collect()
}

/// The unused slot number `number` of a document. It looks like the others, opens by nothing, and is the same on every
/// device, as it is derived from `secret`, which every user has ([`EpochKeys::unused_slots_secret`](crate::EpochKeys::unused_slots_secret)), and its number.
#[must_use]
pub fn unused_key_slot(secret: &Secret, cost: PasswordCost, number: u64) -> Vec<u8> {
    let mut slot = clear_before_locator(cost).to_vec();
    slot.resize(KEY_SLOT, 0);
    let info: [&[u8]; 2] = [b"claudia 1 unused key slot\0", &number.to_be_bytes()];
    derive_into(secret.bytes(), &info, &mut slot[COST_END..]);
    slot
}

#[cfg(test)]
mod tests;

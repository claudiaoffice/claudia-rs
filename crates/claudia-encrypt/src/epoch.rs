//! The keys of an epoch (D3193): one for each part of a document, whom they are given to, and what is sealed with them.
//!
//! A part's key seals nothing itself. HKDF derives a key from it for each kind of object and each opening or record (D3192).

use zeroize::Zeroizing;

use crate::hash::{derive_key, sha256_of};
use crate::hpke::{self, is_key};
use crate::sealing::{self, NONCE, TAG};
use crate::{Error, PUBLIC_KEY, ReceivingKeyPair, ReceivingPublicKey, Secret, random};

/// The id of an epoch: that of the people record that began it.
pub type EpochId = [u8; 32];

/// The parts of a document, in the order their keys and hashes are written.
const PARTS: [&[u8]; 4] = [b"people\0", b"view\0", b"steps\0", b"chat\0"];

/// What is sealed with a key of an epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SealedKind {
    /// A people record (D3197).
    PeopleRecord,
    /// Who opened a replica, and on which device.
    OpeningRecord,
    /// All of a step but its command: its parents, its branch, its times.
    StepPast,
    /// A step's command.
    StepCommand,
    /// A claim or a release.
    LockEntry,
    /// What a device has, for pruning locks.
    Acknowledgement,
    /// Where somebody is.
    Presence,
    /// What somebody is typing.
    Preview,
    /// The text as it is now, for those who may only look (D3198).
    View,
}

impl SealedKind {
    /// What the key for this kind is derived for, ended by a zero byte, so that none is the beginning of another.
    fn label(self) -> &'static [u8] {
        match self {
            Self::PeopleRecord => b"people record\0",
            Self::OpeningRecord => b"opening record\0",
            Self::StepPast => b"step past\0",
            Self::StepCommand => b"step command\0",
            Self::LockEntry => b"lock entry\0",
            Self::Acknowledgement => b"acknowledgement\0",
            Self::Presence => b"presence\0",
            Self::Preview => b"preview\0",
            Self::View => b"view\0",
        }
    }
}

/// The key for the objects of one kind in one opening, or for one record or view.
#[derive(Debug)]
pub struct ObjectKey(Secret);

impl ObjectKey {
    /// The key derived from the part's key `part` for the use `label` names, of `of`.
    fn derive(part: &Secret, label: &[u8], of: &[u8]) -> Self {
        Self(derive_key(part.bytes(), &[b"claudia 1 sealing ", label, of]).into())
    }

    /// Seals `content`; it opens only beside the same `clear`, which stays readable outside.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn seal(&self, clear: &[u8], content: &[u8]) -> Result<Vec<u8>, Error> {
        sealing::seal(self.0.bytes(), clear, content)
    }

    /// What was sealed with this key beside `clear`; `None` when `sealed` is not that.
    #[must_use]
    pub fn open(&self, clear: &[u8], sealed: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
        sealing::open(self.0.bytes(), clear, sealed)
    }
}

/// The keys of one epoch that somebody has: all four, or those of someone who may only look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpochKeys {
    people: Secret,
    view: Secret,
    /// The keys of the steps and the chat, which only owners and editors have.
    steps_and_chat: Option<(Secret, Secret)>,
}

impl EpochKeys {
    /// The keys of a new epoch.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn draw() -> Result<Self, Error> {
        Ok(Self {
            people: Secret::draw()?,
            view: Secret::draw()?,
            steps_and_chat: Some((Secret::draw()?, Secret::draw()?)),
        })
    }

    /// All four keys, in the order of [`PARTS`].
    fn of_bytes(keys: &[[u8; 32]; 4]) -> Self {
        let [people, view, steps, chat] = keys.each_ref().map(Secret::copy_of);
        Self {
            people,
            view,
            steps_and_chat: Some((steps, chat)),
        }
    }

    /// Those of them that someone who may only look gets.
    #[must_use]
    pub fn for_viewer(&self) -> Self {
        Self {
            steps_and_chat: None,
            ..self.clone()
        }
    }

    /// The keys here, in the order of [`PARTS`].
    fn by_part(&self) -> impl Iterator<Item = &Secret> {
        let more = self.steps_and_chat.iter().flat_map(|(steps, chat)| [steps, chat]);
        [&self.people, &self.view].into_iter().chain(more)
    }

    /// The hashes of the four keys, which the people record that begins the epoch says; `None` when not all are here.
    #[must_use]
    pub fn hashes(&self) -> Option<EpochKeyHashes> {
        let mut hashes = [[0; 32]; 4];
        self.steps_and_chat.as_ref()?;
        for (hash, (part, key)) in hashes.iter_mut().zip(PARTS.iter().zip(self.by_part())) {
            *hash = hash_of(part, key);
        }
        Some(EpochKeyHashes(hashes))
    }

    /// Whether every key here is the one `hashes` say. HPKE proves nothing of who sealed: without this, somebody removed
    /// could hand out keys of their own (D3193).
    fn fit(&self, hashes: &EpochKeyHashes) -> bool {
        let said = PARTS.iter().zip(self.by_part()).zip(&hashes.0);
        said.into_iter().all(|((part, key), hash)| hash_of(part, key) == *hash)
    }

    /// The key for objects of the kind `kind` of the opening or record `of`; `None` when the keys here have not the part it
    /// belongs to.
    #[must_use]
    pub fn object_key(&self, kind: SealedKind, of: &[u8]) -> Option<ObjectKey> {
        let part = match kind {
            SealedKind::PeopleRecord => &self.people,
            SealedKind::View => &self.view,
            // Each by its name, so that the compiler asks for the part of a kind that is added.
            SealedKind::OpeningRecord
            | SealedKind::StepPast
            | SealedKind::StepCommand
            | SealedKind::LockEntry
            | SealedKind::Acknowledgement
            | SealedKind::Presence
            | SealedKind::Preview => &self.steps_and_chat.as_ref()?.0,
        };
        Some(ObjectKey::derive(part, kind.label(), of))
    }

    /// Seals `older`, the keys of the earlier epoch `epoch`, each with the key of the same part here: whoever has this epoch's
    /// can read back, in the parts they may. `None` when either has not all four.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn seal_older(&self, epoch: &EpochId, older: &Self) -> Result<Option<Vec<u8>>, Error> {
        if self.steps_and_chat.is_none() || older.steps_and_chat.is_none() {
            return Ok(None);
        }
        let mut sealed = Vec::with_capacity(PARTS.len() * OLDER_KEY);
        for (newer, older) in self.by_part().zip(older.by_part()) {
            sealed.extend(ObjectKey::derive(newer, OLDER_EPOCH, epoch).seal(&[], older.bytes())?);
        }
        Ok(Some(sealed))
    }

    /// The keys of the earlier epoch `epoch` that `sealed` holds, for the parts whose keys are here; `None` when it does not
    /// open, or they are not those `hashes` say.
    #[must_use]
    pub fn open_older(&self, epoch: &EpochId, hashes: &EpochKeyHashes, sealed: &[u8]) -> Option<Self> {
        let (sealed, rest) = sealed.as_chunks::<OLDER_KEY>();
        if sealed.len() != PARTS.len() || !rest.is_empty() {
            return None;
        }
        let mut keys = Zeroizing::new([[0; 32]; 4]);
        for ((newer, sealed), key) in self.by_part().zip(sealed).zip(keys.iter_mut()) {
            let opened = ObjectKey::derive(newer, OLDER_EPOCH, epoch).open(&[], sealed)?;
            key.copy_from_slice(&opened);
        }
        let older = Self::of_bytes(&keys);
        let older = if self.steps_and_chat.is_some() {
            older
        } else {
            older.for_viewer()
        };
        older.fit(hashes).then_some(older)
    }
}

/// What the key that seals an older epoch's is derived for.
const OLDER_EPOCH: &[u8] = b"older epoch\0";

/// How many bytes one sealed key of an older epoch has.
const OLDER_KEY: usize = NONCE + 32 + TAG;

/// The hashes of an epoch's four keys, in the order of the parts people, view, steps and chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpochKeyHashes(pub [[u8; 32]; 4]);

fn hash_of(part: &[u8], key: &Secret) -> [u8; 32] {
    sha256_of(&[b"claudia 1 epoch key of ", part, key.bytes()])
}

/// How an entry reaches its holder.
#[derive(Debug, Clone, Copy)]
pub enum KeyHolder<'a> {
    /// By the secret in the holder's own key slot, for whoever has it: no public key is needed, which a quantum computer
    /// could break one day.
    Own(&'a Secret),
    /// By the holder's public key.
    Receiving(&'a ReceivingPublicKey),
}

/// How many bytes an entry holds: whether there are all four keys, then four, those missing as zeros.
const HELD: usize = 1 + 4 * 32;

/// How many bytes every entry has: a point, then what is sealed.
pub const EPOCH_ENTRY: usize = PUBLIC_KEY + NONCE + HELD + TAG;

/// Unused entries bring their number up to a multiple of this.
const ENTRIES_TOGETHER: usize = 8;

/// The entries by which `holders` get the keys of the epoch `epoch`, each the keys given beside them. All look alike: they
/// have one length and begin with a point of the curve; unused ones bring their number up to a multiple of 8, and their
/// order says nothing. A holder whose public key is none gets an entry nobody opens, so that they hold up no one else.
///
/// # Errors
///
/// When the system gives no random numbers.
pub fn epoch_entries(epoch: &EpochId, holders: &[(KeyHolder<'_>, &EpochKeys)]) -> Result<Vec<Vec<u8>>, Error> {
    let mut entries = Vec::with_capacity(holders.len().next_multiple_of(ENTRIES_TOGETHER));
    for (holder, keys) in holders {
        entries.push(match holder {
            KeyHolder::Own(secret) => own_entry(epoch, secret, keys)?,
            KeyHolder::Receiving(key) if is_key(key) => {
                // As long as an own entry, which has a nonce.
                let padded = Zeroizing::new([&held(keys)[..], &[0; NONCE]].concat());
                hpke::seal(key, ENTRY, epoch, &padded)?
            }
            KeyHolder::Receiving(_) => unused_entry()?,
        });
    }
    while !entries.len().is_multiple_of(ENTRIES_TOGETHER) {
        entries.push(unused_entry()?);
    }
    entries.sort_unstable();
    Ok(entries)
}

/// The keys of the epoch `epoch` that one of `entries` holds for whoever has `receiving` and `own`; `None` when none does.
/// Those that are not what `hashes` say are passed over. Of several, one with all four keys counts first: whoever may only
/// look and becomes an editor gets a second entry.
#[must_use]
pub fn open_epoch_entry(
    entries: &[impl AsRef<[u8]>],
    epoch: &EpochId,
    hashes: &EpochKeyHashes,
    receiving: &ReceivingKeyPair,
    own: &Secret,
) -> Option<EpochKeys> {
    let entries = || {
        entries
            .iter()
            .map(AsRef::as_ref)
            .filter(|entry| entry.len() == EPOCH_ENTRY)
    };
    // Trying one's own secret costs next to nothing, so all are tried with it first.
    let by_own = entries().filter_map(|entry| open_own_entry(epoch, own, entry));
    let by_receiving = entries().filter_map(|entry| hpke::open(receiving, ENTRY, epoch, entry));
    let mut viewers = None;
    for keys in by_own.chain(by_receiving).filter_map(|held| keys_of(&held)) {
        if keys.fit(hashes) {
            if keys.steps_and_chat.is_some() {
                return Some(keys);
            }
            viewers = Some(keys);
        }
    }
    viewers
}

/// What HPKE seals an entry for.
const ENTRY: &[u8] = b"claudia 1 epoch entry";

/// An entry sealed with the holder's own secret. The point before it is there only to look like the others; the key is
/// derived for it, so that it seals once.
fn own_entry(epoch: &EpochId, secret: &Secret, keys: &EpochKeys) -> Result<Vec<u8>, Error> {
    let point = ReceivingKeyPair::draw()?.public()?;
    let sealed = own_entry_key(secret, &point.0).seal(epoch, &held(keys)[..])?;
    Ok([&point.0[..], &sealed].concat())
}

fn open_own_entry(epoch: &EpochId, secret: &Secret, entry: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    let (point, sealed) = entry.split_first_chunk::<PUBLIC_KEY>()?;
    own_entry_key(secret, point).open(epoch, sealed)
}

fn own_entry_key(secret: &Secret, point: &[u8; PUBLIC_KEY]) -> ObjectKey {
    ObjectKey::derive(secret, b"own epoch entry\0", point)
}

/// An entry nobody opens.
fn unused_entry() -> Result<Vec<u8>, Error> {
    let point = ReceivingKeyPair::draw()?.public()?;
    let rest: [u8; EPOCH_ENTRY - PUBLIC_KEY] = random::bytes()?;
    Ok([&point.0[..], &rest].concat())
}

/// `keys` as an entry holds them.
fn held(keys: &EpochKeys) -> Zeroizing<[u8; HELD]> {
    let mut held = Zeroizing::new([0; HELD]);
    held[0] = u8::from(keys.steps_and_chat.is_some());
    for (place, key) in held[1..].chunks_mut(32).zip(keys.by_part()) {
        place.copy_from_slice(key.bytes());
    }
    held
}

/// The keys `held` holds, as [`held`] wrote them; what follows them is passed over.
fn keys_of(held: &[u8]) -> Option<EpochKeys> {
    let (&[all], held) = held.split_first_chunk()?;
    let (keys, _) = held.as_chunks::<32>();
    let keys = EpochKeys::of_bytes(keys.first_chunk()?);
    Some(if all == 1 { keys } else { keys.for_viewer() })
}

#[cfg(test)]
mod tests;

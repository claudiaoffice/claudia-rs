//! The keys of an epoch (D3193): one for each part of a document, whom they are given to, and what is sealed with them.
//!
//! A part's key seals nothing itself. HKDF derives a key from it for each kind of object and each opening or record (D3192).

use zeroize::Zeroizing;

use crate::hash::{derive_key, sha256_of};
use crate::hpke::{self, is_key};
use crate::sealing::{self, NONCE, TAG};
use crate::{Error, PUBLIC_KEY, ReceivingKeyPair, ReceivingPublicKey, Secret, random};

/// The parts of a document, in the order their keys and hashes are written.
const PARTS: [&[u8]; 4] = [b"people\0", b"view\0", b"steps\0", b"chat\0"];

/// What is sealed with a key of an epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SealedKind {
    /// The key of a people record (D3197), for each epoch that opens it.
    PeopleRecord,
    /// What finds the document between devices while the epoch lasts (D3187).
    AccessKey,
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
            Self::AccessKey => b"access key\0",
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

    /// A new key, for one object that several other keys open.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn draw() -> Result<Self, Error> {
        Secret::draw().map(Self)
    }

    /// The key a user's unfinished typing is kept with beside the document's file, made from the secret `own` in their key slot
    /// (D3188).
    #[must_use]
    pub fn of_unfinished_typing(own: &Secret) -> Self {
        Self::derive(own, b"unfinished typing\0", &[])
    }

    /// An access key, to be sealed as any key is.
    pub(crate) fn of_access_key(key: &Secret) -> Self {
        Self(key.clone())
    }

    pub(crate) fn into_secret(self) -> Secret {
        self.0
    }

    /// Seals the key `other` with this one, beside `clear`.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn seal_key(&self, clear: &[u8], other: &Self) -> Result<[u8; SEALED_KEY], Error> {
        let mut sealed = [0; SEALED_KEY];
        sealed.copy_from_slice(&self.seal(clear, other.0.bytes())?);
        Ok(sealed)
    }

    /// The key that [`seal_key`](Self::seal_key) sealed beside `clear`; `None` when `sealed` is not that.
    #[must_use]
    pub fn open_key(&self, clear: &[u8], sealed: &[u8]) -> Option<Self> {
        let opened = self.open(clear, sealed)?;
        Some(Self(Secret::copy_of(opened.as_slice().try_into().ok()?)))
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

/// How many bytes a sealed key has: its nonce, the key and the tag.
pub const SEALED_KEY: usize = NONCE + 32 + TAG;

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

    /// Keys of the document `document` that anybody can work out: they keep nothing secret. A document's file is sealed with them only
    /// until its epochs begin (Taiga #1226, part 4), so that every byte is as it will be. Never in a version somebody uses.
    #[must_use]
    pub fn known_to_everybody(document: &[u8]) -> Self {
        let keys = PARTS.map(|part| *derive_key(b"claudia keys that are not secret", &[part, document]));
        Self::of_bytes(&keys)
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
    #[must_use]
    pub fn fit(&self, hashes: &EpochKeyHashes) -> bool {
        let said = PARTS.iter().zip(self.by_part()).zip(&hashes.0);
        said.into_iter().all(|((part, key), hash)| hash_of(part, key) == *hash)
    }

    /// What the access key of the epoch whose keys have `hashes`, these, is sealed with.
    pub(crate) fn access_key_key(&self, hashes: &EpochKeyHashes) -> ObjectKey {
        ObjectKey::derive(&self.people, SealedKind::AccessKey.label(), &hashes.fingerprint())
    }

    /// The key for objects of the kind `kind` of the opening or record `of`; `None` when the keys here have not the part it
    /// belongs to.
    #[must_use]
    pub fn object_key(&self, kind: SealedKind, of: &[u8]) -> Option<ObjectKey> {
        let part = match kind {
            SealedKind::PeopleRecord | SealedKind::AccessKey => &self.people,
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

    /// Seals `older`, the keys of an earlier epoch, each with the key of the same part here: whoever has this epoch's
    /// can read back, in the parts they may. `None` when either has not all four.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn seal_older(&self, older: &Self) -> Result<Option<[u8; OLDER_EPOCH_KEYS]>, Error> {
        let (Some(hashes), Some(_)) = (older.hashes(), &self.steps_and_chat) else {
            return Ok(None);
        };
        let mut sealed = [0; OLDER_EPOCH_KEYS];
        let places = sealed.chunks_mut(SEALED_KEY);
        for ((newer, older), place) in self.by_part().zip(older.by_part()).zip(places) {
            place.copy_from_slice(&older_key(newer, &hashes).seal(&[], older.bytes())?);
        }
        Ok(Some(sealed))
    }

    /// The keys of the earlier epoch whose keys have `hashes`, which `sealed` holds, for the parts whose keys are here; `None` when
    /// it does not open, or they are not those.
    #[must_use]
    pub fn open_older(&self, hashes: &EpochKeyHashes, sealed: &[u8]) -> Option<Self> {
        let (sealed, rest) = sealed.as_chunks::<SEALED_KEY>();
        if sealed.len() != PARTS.len() || !rest.is_empty() {
            return None;
        }
        let mut keys = Zeroizing::new([[0; 32]; 4]);
        for ((newer, sealed), key) in self.by_part().zip(sealed).zip(keys.iter_mut()) {
            let opened = older_key(newer, hashes).open(&[], sealed)?;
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

/// How many bytes the sealed keys of an older epoch have.
pub const OLDER_EPOCH_KEYS: usize = PARTS.len() * SEALED_KEY;

/// The key by which `newer`, a part's key, opens that of the same part in the older epoch whose keys have `hashes`.
fn older_key(newer: &Secret, hashes: &EpochKeyHashes) -> ObjectKey {
    ObjectKey::derive(newer, b"older epoch\0", &hashes.fingerprint())
}

/// The hashes of an epoch's four keys, in the order of the parts people, view, steps and chat.
///
/// What gives an epoch's keys to somebody is bound to these, not to the epoch's name: that is the id of a people record, which itself
/// says what gives them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct EpochKeyHashes(pub [[u8; 32]; 4]);

impl EpochKeyHashes {
    /// One hash that stands for all four.
    #[must_use]
    pub fn fingerprint(&self) -> [u8; 32] {
        sha256_of(&[b"claudia 1 keys of an epoch\0", self.0.as_flattened()])
    }
}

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

/// How many bytes stand at the beginning of an entry by which its holder finds it.
const MARK: usize = 8;

/// How many bytes every entry has: a mark, a point, then what is sealed.
pub const EPOCH_ENTRY: usize = MARK + PUBLIC_KEY + NONCE + HELD + TAG;

/// What the marks of a line's entries are made with, so that whoever knows it finds their own entry without trying all. Only the sealed
/// people record that names the line says it: to everybody else the marks are random bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryMarks(pub [u8; 32]);

impl EntryMarks {
    /// New ones, for one line.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn draw() -> Result<Self, Error> {
        random::bytes().map(Self)
    }

    fn of(&self, holder: &ReceivingPublicKey) -> [u8; MARK] {
        let made = derive_key(&self.0, &[b"claudia 1 mark of an epoch entry\0", &holder.0]);
        let mut mark = [0; MARK];
        mark.copy_from_slice(&made[..MARK]);
        mark
    }
}

/// Unused entries bring their number up to a multiple of this.
const ENTRIES_TOGETHER: usize = 8;

/// The entries by which `holders` get keys of the epoch whose keys have `hashes`, each the keys given beside them, those by a public
/// key marked with `marks`. All look alike: they
/// have one length and, after a mark, a point of the curve; unused ones bring their number up to a multiple of 8, and their
/// order says nothing. A holder whose public key is none gets an entry nobody opens, so that they hold up no one else.
///
/// # Errors
///
/// When the system gives no random numbers.
pub fn epoch_entries(
    hashes: &EpochKeyHashes,
    holders: &[(KeyHolder<'_>, &EpochKeys)],
    marks: &EntryMarks,
) -> Result<Vec<Vec<u8>>, Error> {
    let epoch = &hashes.fingerprint();
    let mut entries = Vec::with_capacity(holders.len().next_multiple_of(ENTRIES_TOGETHER));
    for (holder, keys) in holders {
        entries.push(match holder {
            KeyHolder::Own(secret) => own_entry(epoch, secret, keys)?,
            KeyHolder::Receiving(key) if is_key(key) => {
                // As long as an own entry, which has a nonce.
                let padded = Zeroizing::new([&held(keys)[..], &[0; NONCE]].concat());
                [&marks.of(key)[..], &hpke::seal(key, ENTRY, epoch, &padded)?].concat()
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

/// What opens the entry of its holder.
#[derive(Debug, Clone, Copy)]
pub enum EntryKey<'a> {
    /// The secret in the holder's own key slot. Trying it costs next to nothing.
    Own(&'a Secret),
    /// The private half of the holder's key pair, and what the entries are marked with. Trying it takes about 0.3 ms, so only
    /// entries with the holder's mark are tried.
    Receiving(&'a ReceivingKeyPair, &'a EntryMarks),
}

/// The keys of the epoch whose keys have `hashes` that one of `entries` holds for whoever has `key`; `None` when none does.
/// Those that don't fit the hashes are passed over. Of several, one with all four keys counts first: whoever may only
/// look and becomes an editor gets a second entry.
#[must_use]
pub fn open_epoch_entry(entries: &[impl AsRef<[u8]>], hashes: &EpochKeyHashes, key: EntryKey<'_>) -> Option<EpochKeys> {
    let epoch = &hashes.fingerprint();
    let own_mark = match key {
        EntryKey::Own(_) => None,
        EntryKey::Receiving(pair, marks) => Some(marks.of(&pair.public().ok()?)),
    };
    let entries = (entries.iter().map(AsRef::as_ref))
        .filter(|entry| entry.len() == EPOCH_ENTRY)
        .filter_map(|entry| entry.split_first_chunk::<MARK>())
        .filter(|(mark, _)| own_mark.is_none_or(|own| own == **mark));
    let most = own_mark.map_or(usize::MAX, |_| ENTRIES_TRIED);
    let opened = entries.take(most).filter_map(|(_, entry)| match key {
        EntryKey::Own(own) => open_own_entry(epoch, own, entry),
        EntryKey::Receiving(pair, _) => hpke::open(pair, ENTRY, epoch, entry),
    });
    let mut viewers = None;
    for keys in opened.filter_map(|held| keys_of(&held)).filter(|keys| keys.fit(hashes)) {
        if keys.steps_and_chat.is_some() {
            return Some(keys);
        }
        viewers = Some(keys);
    }
    viewers
}

/// How many entries with one mark are tried: honestly there is one, but whoever knows what the marks are made with can put the same on
/// all of them.
const ENTRIES_TRIED: usize = 4;

/// What HPKE seals an entry for.
const ENTRY: &[u8] = b"claudia 1 epoch entry";

/// An entry sealed with the holder's own secret. The point before it is there only to look like the others; the key is
/// derived for it, so that it seals once.
fn own_entry(epoch: &[u8; 32], secret: &Secret, keys: &EpochKeys) -> Result<Vec<u8>, Error> {
    let point = ReceivingKeyPair::draw()?.public()?;
    let sealed = own_entry_key(secret, &point.0).seal(epoch, &held(keys)[..])?;
    Ok([&random::bytes::<MARK>()?[..], &point.0, &sealed].concat())
}

fn open_own_entry(epoch: &[u8; 32], secret: &Secret, entry: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    let (point, sealed) = entry.split_first_chunk::<PUBLIC_KEY>()?;
    own_entry_key(secret, point).open(epoch, sealed)
}

fn own_entry_key(secret: &Secret, point: &[u8; PUBLIC_KEY]) -> ObjectKey {
    ObjectKey::derive(secret, b"own epoch entry\0", point)
}

/// An entry nobody opens.
fn unused_entry() -> Result<Vec<u8>, Error> {
    let point = ReceivingKeyPair::draw()?.public()?;
    let rest: [u8; EPOCH_ENTRY - MARK - PUBLIC_KEY] = random::bytes()?;
    Ok([&random::bytes::<MARK>()?[..], &point.0, &rest].concat())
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

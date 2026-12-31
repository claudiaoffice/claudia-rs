//! What the kernel asks of the cryptography (D3196, D3274): the checks of a device that can read nothing, and the opening and sealing for
//! who is signed in.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, PoisonError, RwLock};

use claudia_core::people::{People, PeopleChange, PeopleRecord};
use claudia_core::replication::{AuthorId, Dot, LockEntry, OpeningId, Primitives, Step};
use claudia_core::storage::{
    Checks, EntryHash, Envelope, NotSealed, Opened, OpeningMark, PeopleRecordId, SealedLock, SealedOpening, SealedStep,
    Seals, UnsealError,
};
use claudia_encrypt::{DeviceId, EpochKeys, ObjectKey, OpeningKey, Secret, SigningKeyPair, VerifyingKey, sha256};

use super::{
    DocumentBytes, OpeningRecord, Place, Stream, check_entry, check_opening, epoch_of, hash_of, open_lock,
    open_opening, open_step, read_entry, seal_lock, seal_opening, seal_step,
};

/// The checks of the document whose creating step names it: with no key at all.
#[derive(Debug, Clone, Copy)]
pub struct DocumentChecks {
    document: DocumentBytes,
}

impl DocumentChecks {
    /// Those of the document whose creating step is `document`.
    #[must_use]
    pub fn new(document: Dot) -> Self {
        Self {
            document: DocumentBytes::of(document),
        }
    }

    fn is_signed(&self, stream: Stream, id: Dot, bytes: &[u8], mark: &OpeningMark) -> bool {
        let place = Place {
            document: self.document,
            opening: id.opening.to_bytes(),
        };
        let key = mark.key.as_slice().try_into().map(VerifyingKey);
        key.is_ok_and(|key| check_entry(stream, bytes, &place, &key).is_some())
    }
}

/// What stands on `bytes` of `stream`, kept under `id`.
fn envelope(stream: Stream, id: Dot, bytes: &[u8]) -> Result<Envelope, UnsealError> {
    let entry = read_entry(stream, bytes).ok_or(UnsealError::Malformed)?;
    let hash = hash_of(stream, bytes).ok_or(UnsealError::Malformed)?;
    let of = |counter| Dot { counter, ..id };
    if entry.counter != id.counter {
        return Err(UnsealError::OtherId {
            found: of(entry.counter),
        });
    }
    Ok(Envelope {
        id,
        // Read only if it doesn't go past the last counter there is.
        last: of(entry.counter + u64::from(entry.dots) - 1),
        previous: entry.previous,
        hash,
    })
}

impl Checks for DocumentChecks {
    fn opening(&self, record: &SealedOpening) -> Option<OpeningMark> {
        let clear = check_opening(self.document, &record.bytes)?;
        (clear.id == record.id.to_bytes()).then(|| OpeningMark {
            key: clear.key.0.to_vec(),
            hash: sha256(&record.bytes),
        })
    }

    fn step(&self, sealed: &SealedStep) -> Result<Envelope, UnsealError> {
        envelope(Stream::Steps, sealed.id, &sealed.bytes)
    }

    fn lock(&self, sealed: &SealedLock) -> Result<Envelope, UnsealError> {
        envelope(Stream::Locks, sealed.id, &sealed.bytes)
    }

    fn is_step_signed(&self, sealed: &SealedStep, mark: &OpeningMark) -> bool {
        self.is_signed(Stream::Steps, sealed.id, &sealed.bytes, mark)
    }

    fn is_lock_signed(&self, sealed: &SealedLock, mark: &OpeningMark) -> bool {
        self.is_signed(Stream::Locks, sealed.id, &sealed.bytes, mark)
    }
}

/// The keys of a document's epochs that who is signed in has, and which one they write with. Copies share it: whoever opens and seals with it has
/// new keys at once.
#[derive(Debug, Clone, Default)]
pub struct Keyring(Arc<RwLock<Keys>>);

#[derive(Debug, Default)]
struct Keys {
    epochs: BTreeMap<PeopleRecordId, EpochKeys>,
    writes: Option<PeopleRecordId>,
    /// The openings of which something didn't open as the keys of its epoch are lacking.
    lacked: BTreeSet<OpeningId>,
}

impl Keyring {
    /// One with `keys`, those of the epoch `epoch`, alone, which is written with.
    #[must_use]
    pub fn of(epoch: PeopleRecordId, keys: EpochKeys) -> Self {
        let keyring = Self::default();
        keyring.set([(epoch, keys)].into(), Some(epoch));
        keyring
    }

    /// Puts `epochs` on it, in place of what was there, of which `writes` is written with.
    pub fn set(&self, epochs: BTreeMap<PeopleRecordId, EpochKeys>, writes: Option<PeopleRecordId>) {
        let mut keys = self.0.write().unwrap_or_else(PoisonError::into_inner);
        keys.epochs = epochs;
        keys.writes = writes;
    }

    /// The epoch that is written with.
    #[must_use]
    pub fn writes(&self) -> Option<PeopleRecordId> {
        self.0.read().unwrap_or_else(PoisonError::into_inner).writes
    }

    /// The openings of which something didn't open since this was last asked, as keys were lacking that are here now.
    #[must_use]
    pub fn no_longer_lacked(&self) -> Vec<OpeningId> {
        let lacked = std::mem::take(&mut self.0.write().unwrap_or_else(PoisonError::into_inner).lacked);
        lacked.into_iter().collect()
    }

    /// The keys of `epoch`, if they are on it.
    pub(crate) fn keys_of(&self, epoch: PeopleRecordId) -> Option<EpochKeys> {
        let keys = self.0.read().unwrap_or_else(PoisonError::into_inner);
        keys.epochs.get(&epoch).cloned()
    }

    fn lacks_for(&self, opening: OpeningId) {
        self.0
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .lacked
            .insert(opening);
    }
}

/// Whose an opening is, by its record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opener {
    /// This user's, who signed it, and the epoch its record names: that of all it makes that names none.
    User(AuthorId, Option<PeopleRecordId>),
    /// Nobody's: no key opens it, or somebody else signed it than it says.
    Nobody,
}

/// Who opened what, as far as it is known. What is in neither waits for a people record. Copies share it: whoever reads with it knows at once
/// what was judged since.
#[derive(Debug, Clone, Default)]
pub struct Openers(Arc<RwLock<BTreeMap<OpeningId, Opener>>>);

impl Openers {
    fn of(&self, opening: OpeningId) -> Option<Opener> {
        let openers = self.0.read().unwrap_or_else(PoisonError::into_inner);
        openers.get(&opening).copied()
    }

    fn insert(&self, opening: OpeningId, opener: Opener) {
        let mut openers = self.0.write().unwrap_or_else(PoisonError::into_inner);
        openers.insert(opening, opener);
    }

    /// Has `opening` be nobody's.
    #[cfg(test)]
    pub(crate) fn is_nobodys(&self, opening: OpeningId) {
        self.insert(opening, Opener::Nobody);
    }

    /// Judges `record`, opened with those of `keyring`, by `people`, the people that the records `here` make. Says
    /// whether it is judged now: it is not while its keys, its user or theirs may still be on their way.
    #[expect(clippy::must_use_candidate, reason = "it is asked again as more comes")]
    pub fn judge(
        &self,
        record: &SealedOpening,
        keyring: &Keyring,
        people: &People,
        here: &BTreeMap<PeopleRecordId, PeopleRecord>,
    ) -> bool {
        let opener = opener_of(record, keyring, people, here);
        if let Some(opener) = opener {
            self.insert(record.id, opener);
        }
        opener.is_some()
    }

    /// Whose the opening with `record` is, as [`judge`](Self::judge) tells it, but nothing is kept: of an opening that has written nothing, and may name
    /// another epoch once it does. `None` when it can't be told yet; nobody's is an error.
    pub(crate) fn user_by(
        &self,
        record: &SealedOpening,
        keyring: &Keyring,
        people: &People,
        here: &BTreeMap<PeopleRecordId, PeopleRecord>,
    ) -> Option<Result<AuthorId, NobodysOpening>> {
        let known = self.of(record.id);
        Some(match known.or_else(|| opener_of(record, keyring, people, here))? {
            Opener::User(user, _) => Ok(user),
            Opener::Nobody => Err(NobodysOpening),
        })
    }

    /// The openings that are nobody's.
    #[must_use]
    pub fn nobodys(&self) -> Vec<OpeningId> {
        let openers = self.0.read().unwrap_or_else(PoisonError::into_inner);
        let nobodys = openers.iter().filter(|(_, opener)| **opener == Opener::Nobody);
        nobodys.map(|(&opening, _)| opening).collect()
    }

    /// Takes everybody at their word who opened something by `records`, as far as `keyring` opens them: for tests of what is in a file.
    pub fn believe(&self, records: &[SealedOpening], keyring: &Keyring) {
        for record in records {
            let epoch = epoch_of(&record.bytes);
            let keys = epoch.and_then(|epoch| keyring.keys_of(epoch));
            let user = keys.and_then(|keys| Some(open_opening(&record.bytes, &keys)?.record.user));
            self.insert(record.id, user.map_or(Opener::Nobody, |user| Opener::User(user, epoch)));
        }
    }
}

/// Whose the opening with `record` is, by the keys of `keyring` and `people`; `None` when that can't be told yet.
fn opener_of(
    record: &SealedOpening,
    keyring: &Keyring,
    people: &People,
    here: &BTreeMap<PeopleRecordId, PeopleRecord>,
) -> Option<Opener> {
    let epoch = epoch_of(&record.bytes);
    let begins = epoch.and_then(|epoch| here.get(&epoch));
    if begins.is_some_and(|record| !matches!(record.change, PeopleChange::EpochBegun { .. })) {
        return Some(Opener::Nobody);
    }
    // Who has fewer than all four keys can't tell.
    let keys = epoch
        .and_then(|epoch| keyring.keys_of(epoch))
        .filter(|keys| keys.hashes().is_some())?;
    open_opening(&record.bytes, &keys).map_or(Some(Opener::Nobody), |opened| {
        let user = opened.record.user;
        let known = people.user(user).or_else(|| people.out(user).map(|(user, _)| user))?;
        let key = known.keys.signing.0.as_slice().try_into().map(VerifyingKey);
        if key.is_ok_and(|key| opened.is_signed_by(&key)) {
            return Some(Opener::User(user, epoch));
        }
        // By a record that is not here yet, they may sign with another key.
        let knows_all = opened.record.knew.iter().all(|record| here.contains_key(record));
        knows_all.then_some(Opener::Nobody)
    })
}

/// No user of the document made an opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NobodysOpening;

/// What this opening signs with, and for whom.
#[derive(Debug, Clone)]
pub struct OwnOpening {
    /// The opening's key, only ever in memory.
    pub key: Arc<OpeningKey>,
    /// Who signed in.
    pub user: AuthorId,
    /// What they sign with.
    pub signing: Arc<SigningKeyPair>,
    /// The device.
    pub device: DeviceId,
    /// The people records known as they signed in.
    pub knew: BTreeSet<PeopleRecordId>,
    /// The secret in their key slot, for what is theirs alone.
    pub secret: Secret,
}

impl OwnOpening {
    /// What the opening's record says.
    #[must_use]
    pub fn record(&self) -> OpeningRecord {
        OpeningRecord {
            user: self.user,
            signed_with: sha256(&self.signing.public().0),
            device: self.device,
            knew: self.knew.clone(),
        }
    }
}

/// The opening and sealing for who is signed in, or only the opening.
#[derive(Debug, Clone)]
pub struct DocumentSeals {
    document: DocumentBytes,
    keyring: Keyring,
    openers: Openers,
    own: Option<OwnOpening>,
}

impl DocumentSeals {
    /// Those of the document whose creating step is `document`, with those of `keyring`, which know `openers`.
    #[must_use]
    pub fn new(document: Dot, keyring: Keyring, openers: Openers, own: Option<OwnOpening>) -> Self {
        if let Some(own) = &own {
            openers.insert(OpeningId::from_bytes(own.key.id()), Opener::User(own.user, None));
        }
        Self {
            document: DocumentBytes::of(document),
            keyring,
            openers,
            own,
        }
    }

    fn place(&self, opening: OpeningId) -> Place {
        Place {
            document: self.document,
            opening: opening.to_bytes(),
        }
    }

    /// This opening, if it is the one that makes `id`.
    fn own(&self, id: OpeningId) -> Result<&OwnOpening, NotSealed> {
        let own = self.own.as_ref().ok_or(NotSealed)?;
        (own.key.id() == id.to_bytes()).then_some(own).ok_or(NotSealed)
    }

    /// The epoch written with, its keys, and how an entry of this opening names it: not at all when its opening's record does.
    fn writes(&self, opening: OpeningId) -> Result<(Option<PeopleRecordId>, EpochKeys), NotSealed> {
        let epoch = self.keyring.writes().ok_or(NotSealed)?;
        let keys = self.keyring.keys_of(epoch).ok_or(NotSealed)?;
        let is_the_records = matches!(self.openers.of(opening), Some(Opener::User(_, of)) if of == Some(epoch));
        Ok(((!is_the_records).then_some(epoch), keys))
    }

    /// What `open` gives of the entry `bytes` of `stream` with the user of `opening` and the keys of its epoch.
    fn open<T>(
        &self,
        (stream, bytes): (Stream, &[u8]),
        opening: OpeningId,
        open: impl FnOnce(&Place, &EpochKeys, AuthorId) -> Option<T>,
    ) -> Opened<T> {
        let (user, of_the_record) = match self.openers.of(opening) {
            None => return Opened::Waits,
            Some(Opener::Nobody) => return Opened::Never,
            Some(Opener::User(user, epoch)) => (user, epoch),
        };
        let Some(entry) = read_entry(stream, bytes) else {
            return Opened::Never;
        };
        let keys = entry
            .epoch
            .or(of_the_record)
            .and_then(|epoch| self.keyring.keys_of(epoch));
        let Some(keys) = keys else {
            self.keyring.lacks_for(opening);
            return Opened::Waits;
        };
        open(&self.place(opening), &keys, user).map_or(Opened::Never, Opened::Read)
    }
}

/// What was sealed; the reason why not is the system's, or that somebody may only look, and is said by the caller.
fn sealed(made: Result<Option<Vec<u8>>, claudia_encrypt::Error>) -> Result<Vec<u8>, NotSealed> {
    made.ok().flatten().ok_or(NotSealed)
}

impl Seals for DocumentSeals {
    fn opening_record(&self) -> Result<SealedOpening, NotSealed> {
        let own = self.own.as_ref().ok_or(NotSealed)?;
        let record = own.record();
        let id = OpeningId::from_bytes(own.key.id());
        let epoch = self.keyring.writes().ok_or(NotSealed)?;
        let keys = self.keyring.keys_of(epoch).ok_or(NotSealed)?;
        let made = seal_opening(self.document, (epoch, &keys), &record, &own.signing, &own.key);
        let bytes = sealed(made)?;
        self.openers.insert(id, Opener::User(own.user, Some(epoch)));
        Ok(SealedOpening { id, bytes })
    }

    fn step(&self, step: &Step<Primitives>, previous: EntryHash) -> Result<SealedStep, NotSealed> {
        let own = self.own(step.id.opening)?;
        let place = self.place(step.id.opening);
        let (epoch, keys) = self.writes(step.id.opening)?;
        let made = seal_step(step, None, &place, (epoch, &keys), previous, &own.key);
        Ok(SealedStep {
            id: step.id,
            bytes: sealed(made)?,
        })
    }

    fn lock(&self, entry: &LockEntry, previous: EntryHash) -> Result<SealedLock, NotSealed> {
        let own = self.own(entry.id.opening)?;
        let place = self.place(entry.id.opening);
        let (epoch, keys) = self.writes(entry.id.opening)?;
        let made = seal_lock(entry, None, &place, (epoch, &keys), previous, &own.key);
        Ok(SealedLock {
            id: entry.id,
            bytes: sealed(made)?,
        })
    }

    fn open_step(&self, sealed: &SealedStep) -> Opened<Step<Primitives>> {
        self.open(
            (Stream::Steps, &sealed.bytes),
            sealed.id.opening,
            |place, keys, user| Some(open_step(&sealed.bytes, place, keys, user)?.step),
        )
    }

    fn open_lock(&self, sealed: &SealedLock) -> Opened<LockEntry> {
        self.open(
            (Stream::Locks, &sealed.bytes),
            sealed.id.opening,
            |place, keys, user| Some(open_lock(&sealed.bytes, place, keys, user)?.entry),
        )
    }

    fn unfinished(&self, typing: &[u8]) -> Result<Vec<u8>, NotSealed> {
        let own = self.own.as_ref().ok_or(NotSealed)?;
        let key = ObjectKey::of_unfinished_typing(&own.secret);
        key.seal(&self.document.0, typing).map_err(|_| NotSealed)
    }

    fn open_unfinished(&self, sealed: &[u8]) -> Option<Vec<u8>> {
        let key = ObjectKey::of_unfinished_typing(&self.own.as_ref()?.secret);
        Some(key.open(&self.document.0, sealed)?.to_vec())
    }
}

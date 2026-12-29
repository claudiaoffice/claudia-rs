//! What the kernel asks of the cryptography (D3196, D3274): the checks of a device that can read nothing, and the opening and sealing for
//! who is signed in.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use claudia_core::people::People;
use claudia_core::replication::{AuthorId, Dot, LockEntry, OpeningId, Primitives, Step};
use claudia_core::storage::{
    Checks, EntryHash, Envelope, NotSealed, Opened, OpeningMark, PeopleRecordId, SealedLock, SealedOpening, SealedStep,
    Seals, UnsealError,
};
use claudia_encrypt::{DeviceId, EpochKeys, OpeningKey, SigningKeyPair, VerifyingKey, sha256};

use super::{
    DocumentBytes, OpeningRecord, Place, Stream, check_entry, check_opening, hash_of, open_lock, open_opening,
    open_step, read_entry, seal_lock, seal_opening, seal_step,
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

/// Whose an opening is, by its record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opener {
    /// This user's, who signed it.
    User(AuthorId),
    /// Nobody's: no key opens it, or somebody else signed it than it says.
    Nobody,
}

/// Who opened what, as far as it is known. What is in neither waits for a people record.
#[derive(Debug, Clone, Default)]
pub struct Openers(BTreeMap<OpeningId, Opener>);

impl Openers {
    /// Judges those of `records` not judged yet, opened with `keys`, by `people`, and says whether one was.
    pub fn judge(&mut self, records: &[SealedOpening], keys: &EpochKeys, people: &People) -> bool {
        let before = self.0.len();
        for record in records {
            if self.0.contains_key(&record.id) {
                continue;
            }
            let judged = match open_opening(&record.bytes, keys) {
                None => Some(Opener::Nobody),
                Some(opened) => {
                    let user = opened.record.user;
                    let known = people.user(user).or_else(|| people.out(user).map(|(user, _)| user));
                    known.map(|known| {
                        let key = known.keys.signing.0.as_slice().try_into().map(VerifyingKey);
                        let signed = key.is_ok_and(|key| opened.is_signed_by(&key));
                        if signed { Opener::User(user) } else { Opener::Nobody }
                    })
                }
            };
            self.0.extend(judged.map(|judged| (record.id, judged)));
        }
        self.0.len() > before
    }

    /// As [`judge`](Self::judge), with everybody taken at their word: for the list of documents, which nobody has signed in for.
    pub fn believe(&mut self, records: &[SealedOpening], keys: &EpochKeys) {
        for record in records {
            let user = open_opening(&record.bytes, keys).map(|opened| opened.record.user);
            self.0.insert(record.id, user.map_or(Opener::Nobody, Opener::User));
        }
    }
}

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
}

/// The opening and sealing for who is signed in, or only the opening, as for the list of documents.
#[derive(Debug, Clone)]
pub struct DocumentSeals {
    document: DocumentBytes,
    epoch: PeopleRecordId,
    keys: EpochKeys,
    openers: Openers,
    own: Option<OwnOpening>,
}

impl DocumentSeals {
    /// Those of the document whose creating step is `document`, with the keys `keys` of the epoch `epoch`, which know `openers`.
    #[must_use]
    pub fn new(
        document: Dot,
        (epoch, keys): (PeopleRecordId, EpochKeys),
        openers: Openers,
        own: Option<OwnOpening>,
    ) -> Self {
        let mut openers = openers;
        if let Some(own) = &own {
            let id = OpeningId::from_bytes(own.key.id());
            openers.0.insert(id, Opener::User(own.user));
        }
        Self {
            document: DocumentBytes::of(document),
            epoch,
            keys,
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

    /// What `open` gives with the user of `opening`.
    fn open<T>(&self, opening: OpeningId, open: impl FnOnce(&Place, AuthorId) -> Option<T>) -> Opened<T> {
        match self.openers.0.get(&opening) {
            None => Opened::Waits,
            Some(Opener::Nobody) => Opened::Never,
            Some(&Opener::User(user)) => open(&self.place(opening), user).map_or(Opened::Never, Opened::Read),
        }
    }
}

/// What was sealed; the reason why not is the system's, or that somebody may only look, and is said by the caller.
fn sealed(made: Result<Option<Vec<u8>>, claudia_encrypt::Error>) -> Result<Vec<u8>, NotSealed> {
    made.ok().flatten().ok_or(NotSealed)
}

impl Seals for DocumentSeals {
    fn opening_record(&self) -> Result<SealedOpening, NotSealed> {
        let own = self.own.as_ref().ok_or(NotSealed)?;
        let record = OpeningRecord {
            user: own.user,
            signed_with: sha256(&own.signing.public().0),
            device: own.device,
            knew: own.knew.clone(),
        };
        let made = seal_opening(self.document, (self.epoch, &self.keys), &record, &own.signing, &own.key);
        Ok(SealedOpening {
            id: OpeningId::from_bytes(own.key.id()),
            bytes: sealed(made)?,
        })
    }

    fn step(&self, step: &Step<Primitives>, previous: EntryHash) -> Result<SealedStep, NotSealed> {
        let own = self.own(step.id.opening)?;
        let place = self.place(step.id.opening);
        let made = seal_step(step, None, &place, (None, &self.keys), previous, &own.key);
        Ok(SealedStep {
            id: step.id,
            bytes: sealed(made)?,
        })
    }

    fn lock(&self, entry: &LockEntry, previous: EntryHash) -> Result<SealedLock, NotSealed> {
        let own = self.own(entry.id.opening)?;
        let place = self.place(entry.id.opening);
        let made = seal_lock(entry, None, &place, (None, &self.keys), previous, &own.key);
        Ok(SealedLock {
            id: entry.id,
            bytes: sealed(made)?,
        })
    }

    fn open_step(&self, sealed: &SealedStep) -> Opened<Step<Primitives>> {
        self.open(sealed.id.opening, |place, user| {
            Some(open_step(&sealed.bytes, place, &self.keys, user)?.step)
        })
    }

    fn open_lock(&self, sealed: &SealedLock) -> Opened<LockEntry> {
        self.open(sealed.id.opening, |place, user| {
            Some(open_lock(&sealed.bytes, place, &self.keys, user)?.entry)
        })
    }
}

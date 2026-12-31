//! Toys in place of cryptography, for tests of what the kernel does with a sealed document (D3196, D3274): what reads and checks it without
//! opening it, and what opens and seals. Hash and signature are no real ones; those are the program's.

#![allow(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::collections::BTreeMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use claudia_core::replication::{AuthorId, Dot, LockEntry, OpeningId, Primitives, Step};
use claudia_core::storage::{
    Checks, EntryHash, Envelope, NotSealed, Opened, OpeningMark, SealedLock, SealedOpening, SealedStep, Seals,
    UnsealError,
};

/// Each test file that shares this uses a part of it: the rest is named here, so that it doesn't count as dead.
const _: () = {
    let _ = (ToySeals::new, user_of);
};

pub(crate) fn hash(parts: &[&[u8]]) -> EntryHash {
    let mut hasher = DefaultHasher::new();
    parts.hash(&mut hasher);
    let mut hash = [0; 32];
    hash[..8].copy_from_slice(&hasher.finish().to_be_bytes());
    hash
}

/// A step or lock entry is its number of dots, the hash before it, its text and its signature. The key that signs is the opening's name.
#[derive(Debug)]
pub(crate) struct Toy;

pub(crate) fn parts(bytes: &[u8]) -> Option<(u8, EntryHash, &[u8], &[u8; 32])> {
    let (signed, signature) = bytes.split_last_chunk::<32>()?;
    let (&dots, rest) = signed.split_first()?;
    let (&previous, text) = rest.split_first_chunk::<32>()?;
    Some((dots, previous, text, signature))
}

pub(crate) fn envelope(id: Dot, bytes: &[u8]) -> Result<Envelope, UnsealError> {
    let (dots, previous, ..) = parts(bytes).ok_or(UnsealError::Malformed)?;
    let last = Dot {
        counter: id.counter + u64::from(dots) - 1,
        ..id
    };
    Ok(Envelope {
        id,
        last,
        previous,
        hash: hash(&[bytes]),
    })
}

pub(crate) fn is_signed(kind: u8, id: Dot, bytes: &[u8], key: &[u8]) -> bool {
    bytes
        .split_last_chunk::<32>()
        .is_some_and(|(signed, signature)| *signature == hash(&[&[kind], key, &id.counter.to_be_bytes(), signed]))
}

impl Checks for Toy {
    fn opening(&self, record: &SealedOpening) -> Option<OpeningMark> {
        (record.bytes == record.id.to_bytes()).then(|| OpeningMark {
            key: record.bytes.clone(),
            hash: hash(&[&record.bytes]),
        })
    }

    fn step(&self, sealed: &SealedStep) -> Result<Envelope, UnsealError> {
        envelope(sealed.id, &sealed.bytes)
    }

    fn lock(&self, sealed: &SealedLock) -> Result<Envelope, UnsealError> {
        envelope(sealed.id, &sealed.bytes)
    }

    fn is_step_signed(&self, sealed: &SealedStep, mark: &OpeningMark) -> bool {
        is_signed(1, sealed.id, &sealed.bytes, &mark.key)
    }

    fn is_lock_signed(&self, sealed: &SealedLock, mark: &OpeningMark) -> bool {
        is_signed(2, sealed.id, &sealed.bytes, &mark.key)
    }
}

pub(crate) fn record(id: OpeningId) -> SealedOpening {
    SealedOpening {
        id,
        bytes: id.to_bytes().to_vec(),
    }
}

/// What one opening makes, sealed as the toys are; and what it opens: of the openings whose user it knows, whatever it says of the author.
#[derive(Debug)]
pub(crate) struct ToySeals {
    pub(crate) opening: OpeningId,
    pub(crate) users: Mutex<BTreeMap<OpeningId, AuthorId>>,
    /// Whether each step says itself who made it, as of openings with several authors.
    pub(crate) believes: bool,
    /// The system gives no random numbers.
    pub(crate) fails: bool,
    /// It gives none from now on for lock entries.
    pub(crate) fails_locks: AtomicBool,
}

impl ToySeals {
    pub(crate) fn new(opening: OpeningId, known: &[OpeningId]) -> Arc<Self> {
        Arc::new(Self {
            opening,
            users: Mutex::new(known.iter().map(|&id| (id, user_of(id))).collect()),
            believes: false,
            fails: false,
            fails_locks: AtomicBool::new(false),
        })
    }

    fn sign(&self, kind: u8, id: Dot, dots: u64, previous: EntryHash, content: &[u8]) -> Result<Vec<u8>, NotSealed> {
        if self.fails || kind == 2 && self.fails_locks.load(Ordering::Relaxed) {
            return Err(NotSealed);
        }
        let mut bytes = [&[u8::try_from(dots).unwrap()], &previous[..], content].concat();
        let signature = hash(&[&[kind], &self.opening.to_bytes(), &id.counter.to_be_bytes(), &bytes]);
        bytes.extend(signature);
        Ok(bytes)
    }

    fn open<T>(&self, id: Dot, bytes: &[u8], read: impl FnOnce(Vec<u8>, Option<AuthorId>) -> Option<T>) -> Opened<T> {
        let user = self.users.lock().unwrap().get(&id.opening).copied();
        if user.is_none() && !self.believes {
            return Opened::Waits;
        }
        let content = parts(bytes).map(|(.., content, _)| content.to_vec());
        content
            .and_then(|content| read(content, user))
            .map_or(Opened::Never, Opened::Read)
    }
}

/// `bytes`, not readable; and readable again.
fn turned(bytes: &[u8]) -> Vec<u8> {
    bytes.iter().map(|byte| !byte).collect()
}

pub(crate) fn user_of(opening: OpeningId) -> AuthorId {
    AuthorId(u64::from(opening.to_bytes()[15]))
}

impl Seals for ToySeals {
    fn opening_record(&self) -> Result<SealedOpening, NotSealed> {
        if self.fails {
            Err(NotSealed)
        } else {
            Ok(record(self.opening))
        }
    }

    fn step(&self, step: &Step<Primitives>, previous: EntryHash) -> Result<SealedStep, NotSealed> {
        let dots = step.last().counter - step.id.counter + 1;
        let bytes = self.sign(1, step.id, dots, previous, &SealedStep::seal(step).bytes)?;
        Ok(SealedStep { id: step.id, bytes })
    }

    fn lock(&self, entry: &LockEntry, previous: EntryHash) -> Result<SealedLock, NotSealed> {
        let bytes = self.sign(2, entry.id, 1, previous, &SealedLock::seal(entry).bytes)?;
        Ok(SealedLock { id: entry.id, bytes })
    }

    fn open_step(&self, sealed: &SealedStep) -> Opened<Step<Primitives>> {
        self.open(sealed.id, &sealed.bytes, |bytes, author| {
            let step = SealedStep { id: sealed.id, bytes }.unseal().ok()?;
            Some(Step {
                author: author.unwrap_or(step.author),
                ..step
            })
        })
    }

    fn open_lock(&self, sealed: &SealedLock) -> Opened<LockEntry> {
        self.open(sealed.id, &sealed.bytes, |bytes, author| {
            let entry = SealedLock { id: sealed.id, bytes }.unseal().ok()?;
            Some(LockEntry {
                author: author.unwrap_or(entry.author),
                ..entry
            })
        })
    }

    fn unfinished(&self, typing: &[u8]) -> Result<Vec<u8>, NotSealed> {
        if self.fails {
            return Err(NotSealed);
        }
        let user = user_of(self.opening).0.to_be_bytes();
        Ok([&hash(&[&user, typing])[..], &turned(typing)].concat())
    }

    fn open_unfinished(&self, sealed: &[u8]) -> Option<Vec<u8>> {
        let (signature, typing) = sealed.split_first_chunk::<32>()?;
        let typing = turned(typing);
        let user = user_of(self.opening).0.to_be_bytes();
        (*signature == hash(&[&user, &typing])).then_some(typing)
    }
}

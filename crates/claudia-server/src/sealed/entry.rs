//! Steps, and claims and releases (D3196, D3274). Each names the hash of the one before it in its opening, so that a good signature on the last
//! one says that nobody but the opening changed any before it.
//!
//! | Bytes | What |
//! | --- | --- |
//! | 1 | The version |
//! | 8 | The counter; the opening stands beside the bytes |
//! | 4 | How many dots it takes |
//! | 1 or 33 | Zero, or one and its epoch, if it is not the opening record's |
//! | 4 or 8 | The size of each sealed piece |
//! | 32 | The hash of the one before; for the first, of the opening record |
//! | | The sealed pieces: of a step its past and its command, of a claim or release one |
//! | 96 | The opening's signature, over where it belongs, all that is in the clear and the hash of each piece |
//!
//! A step's two pieces are apart, so that one day an owner can take a command out and leave the past, by which the others know the
//! step (redaction).

use std::collections::BTreeSet;

use claudia_core::replication::{AuthorId, Dot, LockEntry, LockKind, OpeningId, Payload as _, Primitives, Step};
use claudia_core::storage::PeopleRecordId;
use claudia_encrypt::{EpochKeys, Error, OpeningKey, SIGNATURE, SealedKind, SignedKind, VerifyingKey, random, sha256};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::reading::{Reading, decoded, encoded};
use super::{Place, VERSION};

/// Which of an opening's two rows an entry is in. Each has counters and hashes of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    /// Its steps.
    Steps,
    /// Its claims and releases.
    Locks,
}

impl Stream {
    /// What each sealed piece of an entry is.
    fn pieces(self) -> &'static [SealedKind] {
        match self {
            Self::Steps => &[SealedKind::StepPast, SealedKind::StepCommand],
            Self::Locks => &[SealedKind::LockEntry],
        }
    }

    fn signed(self) -> SignedKind {
        match self {
            Self::Steps => SignedKind::Step,
            Self::Locks => SignedKind::LockEntry,
        }
    }
}

/// What everybody can read of an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// Its first counter, from 1.
    pub counter: u64,
    /// How many dots it takes: of a claim or release, one.
    pub dots: u32,
    /// The epoch it is sealed with; `None` for that of its opening record.
    pub epoch: Option<PeopleRecordId>,
    /// The hash of the entry before it in its opening, or, of the first, the SHA-256 of the opening record.
    pub previous: [u8; 32],
}

/// How much more a sealed piece has than what it holds: a nonce and a tag.
const SEALED_MORE: usize = 12 + 16;

/// How many random bytes stand before a command, so that nobody can try out by its hash what it was.
const SALT: usize = 16;

/// A step's past, as it is sealed.
#[derive(Serialize, Deserialize)]
struct Past {
    parents: Vec<Dot>,
    branch: Dot,
    undoes: Option<Dot>,
    lamport: u64,
    time: u64,
    knew: Option<BTreeSet<PeopleRecordId>>,
}

/// A claim or release, as it is sealed.
#[derive(Serialize, Deserialize)]
struct Lock {
    parents: Vec<Dot>,
    lamport: u64,
    time: u64,
    kind: LockKind,
    knew: Option<BTreeSet<PeopleRecordId>>,
}

/// A step, opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedStep {
    /// The step, its author the user of its opening.
    pub step: Step<Primitives>,
    /// The people records its author knew that no other of them names; `None` when they were those of the opening's step before.
    pub knew: Option<BTreeSet<PeopleRecordId>>,
}

/// A claim or release, opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedLock {
    /// The claim or release, its author the user of its opening.
    pub entry: LockEntry,
    /// As [`OpenedStep::knew`].
    pub knew: Option<BTreeSet<PeopleRecordId>>,
}

/// The hash by which the next entry of the opening names the entry `bytes` of `stream`: of what is in the clear, the hash of each sealed
/// piece, and the signature; `None` when they are no entry. Without the signature somebody could change one in the middle, which this
/// device would not notice and every other would refuse. By the hashes of the pieces it stays the same when a command is taken out
/// one day.
#[must_use]
pub fn hash_of(stream: Stream, bytes: &[u8]) -> Option<[u8; 32]> {
    let parts = parts(stream, bytes)?;
    Some(sha256(
        &[&signed_bytes(parts.clear, &parts.pieces)[..], parts.signature].concat(),
    ))
}

/// `step`, made by `opening`, sealed with `keys` for the epoch `epoch` names, after the entry whose hash is `previous`. `None` when
/// the keys are those of somebody who may only look.
///
/// # Errors
///
/// When the system gives no random numbers.
pub fn seal_step(
    step: &Step<Primitives>,
    knew: Option<BTreeSet<PeopleRecordId>>,
    place: &Place,
    (epoch, keys): (Option<PeopleRecordId>, &EpochKeys),
    previous: [u8; 32],
    opening: &OpeningKey,
) -> Result<Option<Vec<u8>>, Error> {
    let contents = contents_of(step, knew)?;
    let clear = Entry {
        counter: step.id.counter,
        dots: step.payload.span().get(),
        epoch,
        previous,
    };
    seal(Stream::Steps, &clear, &contents, place, keys, opening)
}

/// What the two pieces of `step` hold: its past, then its command.
fn contents_of(
    step: &Step<Primitives>,
    knew: Option<BTreeSet<PeopleRecordId>>,
) -> Result<[Zeroizing<Vec<u8>>; 2], Error> {
    let past = Past {
        parents: step.parents.clone(),
        branch: step.branch,
        undoes: step.undoes,
        lamport: step.lamport,
        time: step.time,
        knew,
    };
    let salt: [u8; SALT] = random::bytes()?;
    let command = Zeroizing::new([&salt[..], &encoded(&step.payload)].concat());
    Ok([encoded(&past), command])
}

/// `entry`, made by `opening`, sealed as [`seal_step`] seals a step.
///
/// # Errors
///
/// As [`seal_step`].
pub fn seal_lock(
    entry: &LockEntry,
    knew: Option<BTreeSet<PeopleRecordId>>,
    place: &Place,
    (epoch, keys): (Option<PeopleRecordId>, &EpochKeys),
    previous: [u8; 32],
    opening: &OpeningKey,
) -> Result<Option<Vec<u8>>, Error> {
    let lock = Lock {
        parents: entry.parents.clone(),
        lamport: entry.lamport,
        time: entry.time,
        kind: entry.kind.clone(),
        knew,
    };
    let clear = Entry {
        counter: entry.id.counter,
        dots: 1,
        epoch,
        previous,
    };
    seal(Stream::Locks, &clear, &[encoded(&lock)], place, keys, opening)
}

fn seal(
    stream: Stream,
    entry: &Entry,
    contents: &[Zeroizing<Vec<u8>>],
    place: &Place,
    keys: &EpochKeys,
    opening: &OpeningKey,
) -> Result<Option<Vec<u8>>, Error> {
    let sizes: Vec<usize> = contents.iter().map(|content| content.len() + SEALED_MORE).collect();
    let clear = clear_bytes(entry, &sizes);
    let beside = [&place.bytes()[..], &clear].concat();
    let mut pieces = Vec::with_capacity(contents.len());
    for (&kind, content) in stream.pieces().iter().zip(contents) {
        let Some(key) = keys.object_key(kind, &place.opening) else {
            return Ok(None);
        };
        pieces.push(key.seal(&beside, content)?);
    }
    let pieces: Vec<&[u8]> = pieces.iter().map(Vec::as_slice).collect();
    let signature = opening.sign(stream.signed(), &signed_bytes(&beside, &pieces))?;
    Ok(Some([&clear[..], &pieces.concat(), &signature].concat()))
}

/// What stands before the sealed pieces, which have `sizes`.
fn clear_bytes(entry: &Entry, sizes: &[usize]) -> Vec<u8> {
    let mut clear = vec![VERSION];
    clear.extend(entry.counter.to_be_bytes());
    clear.extend(entry.dots.to_be_bytes());
    match entry.epoch {
        None => clear.push(0),
        Some(epoch) => {
            clear.push(1);
            clear.extend(epoch.0);
        }
    }
    for &size in sizes {
        // A step has 4 MiB at most (D3163); one larger than a number of four bytes can say is refused by its size.
        clear.extend(u32::try_from(size).unwrap_or(u32::MAX).to_be_bytes());
    }
    clear.extend(entry.previous);
    clear
}

/// What the opening signs: where the entry belongs and what is in the clear, `beside`, and the hash of each of `pieces`.
fn signed_bytes(beside: &[u8], pieces: &[&[u8]]) -> Vec<u8> {
    let mut signed = beside.to_vec();
    for piece in pieces {
        signed.extend(sha256(piece));
    }
    signed
}

/// An entry's bytes, taken apart.
struct Parts<'a> {
    entry: Entry,
    clear: &'a [u8],
    pieces: Vec<&'a [u8]>,
    signature: &'a [u8],
}

fn parts(stream: Stream, bytes: &[u8]) -> Option<Parts<'_>> {
    let mut reading = Reading(bytes);
    reading.exactly(VERSION)?;
    let counter = u64::from_be_bytes(reading.array()?);
    let dots = u32::from_be_bytes(reading.array()?);
    let epoch = match reading.array()? {
        [0] => None,
        [1] => Some(reading.record_id()?),
        _ => return None,
    };
    let sizes: Vec<usize> = (stream.pieces().iter())
        .map(|_| reading.length())
        .collect::<Option<_>>()?;
    let previous = reading.array()?;
    let clear = &bytes[..bytes.len() - reading.0.len()];
    let pieces = sizes
        .into_iter()
        .map(|size| reading.bytes(size))
        .collect::<Option<_>>()?;
    let signature = reading.bytes(SIGNATURE)?;
    reading.end()?;
    let has_dots = counter > 0 && dots > 0 && counter.checked_add(u64::from(dots)).is_some();
    let entry = Entry {
        counter,
        dots,
        epoch,
        previous,
    };
    (has_dots && (stream == Stream::Steps || dots == 1)).then_some(Parts {
        entry,
        clear,
        pieces,
        signature,
    })
}

/// What everybody can read of the entry `bytes` of `stream`; `None` when they are none. Nothing is checked by it: that is for
/// [`check_entry`], or for the hash that the entry after it names.
#[must_use]
pub fn read_entry(stream: Stream, bytes: &[u8]) -> Option<Entry> {
    parts(stream, bytes).map(|parts| parts.entry)
}

/// What everybody can read of the entry `bytes` of `stream`, if the opening at `place`, which signs with `key`, made it there.
#[must_use]
pub fn check_entry(stream: Stream, bytes: &[u8], place: &Place, key: &VerifyingKey) -> Option<Entry> {
    let parts = parts(stream, bytes)?;
    let beside = [&place.bytes()[..], parts.clear].concat();
    key.verifies(stream.signed(), &signed_bytes(&beside, &parts.pieces), parts.signature)
        .then_some(parts.entry)
}

/// What the sealed pieces of the entry `bytes` hold.
fn open(stream: Stream, bytes: &[u8], place: &Place, keys: &EpochKeys) -> Option<(Entry, Vec<Zeroizing<Vec<u8>>>)> {
    let parts = parts(stream, bytes)?;
    let beside = [&place.bytes()[..], parts.clear].concat();
    let opened = stream.pieces().iter().zip(&parts.pieces);
    let opened = opened.map(|(&kind, piece)| keys.object_key(kind, &place.opening)?.open(&beside, piece));
    Some((parts.entry, opened.collect::<Option<_>>()?))
}

/// The step in `bytes`, which was checked, of the opening at `place`, whose user is `author`, opened with `keys`, those of its
/// epoch. `None` when they don't open it, or what it holds is no step that takes as many dots as it says.
#[must_use]
pub fn open_step(bytes: &[u8], place: &Place, keys: &EpochKeys, author: AuthorId) -> Option<OpenedStep> {
    let (entry, opened) = open(Stream::Steps, bytes, place, keys)?;
    let [past, command] = opened.as_slice() else {
        return None;
    };
    let past: Past = decoded(past)?;
    let payload: Primitives = decoded(command.get(SALT..)?)?;
    (payload.span().get() == entry.dots).then(|| OpenedStep {
        step: Step {
            id: dot(place, &entry),
            author,
            time: past.time,
            parents: past.parents,
            branch: past.branch,
            undoes: past.undoes,
            lamport: past.lamport,
            payload,
        },
        knew: past.knew,
    })
}

/// The claim or release in `bytes`, opened as [`open_step`] opens a step.
#[must_use]
pub fn open_lock(bytes: &[u8], place: &Place, keys: &EpochKeys, author: AuthorId) -> Option<OpenedLock> {
    let (entry, opened) = open(Stream::Locks, bytes, place, keys)?;
    let lock: Lock = decoded(opened.first()?)?;
    Some(OpenedLock {
        entry: LockEntry {
            id: dot(place, &entry),
            author,
            time: lock.time,
            parents: lock.parents,
            lamport: lock.lamport,
            kind: lock.kind,
        },
        knew: lock.knew,
    })
}

fn dot(place: &Place, entry: &Entry) -> Dot {
    Dot {
        opening: OpeningId::from_bytes(place.opening),
        counter: entry.counter,
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// What the pieces of `step` hold.
    pub(in crate::sealed) fn contents(step: &Step<Primitives>) -> (Vec<u8>, Vec<u8>) {
        let [past, command] = contents_of(step, None).unwrap();
        (past.to_vec(), command.to_vec())
    }

    /// A step that says `entry` and holds `contents`, as a changed claudia could make it.
    pub(in crate::sealed) fn sealed(
        entry: &Entry,
        contents: &[Vec<u8>],
        place: &Place,
        keys: &EpochKeys,
        opening: &OpeningKey,
    ) -> Vec<u8> {
        let contents: Vec<_> = contents.iter().cloned().map(Zeroizing::new).collect();
        seal(Stream::Steps, entry, &contents, place, keys, opening)
            .unwrap()
            .unwrap()
    }
}

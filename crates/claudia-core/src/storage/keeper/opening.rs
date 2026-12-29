//! Opening a keeper from a store: which steps and lock entries there still stand as their openings made them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::{Keeper, Known};
use crate::replication::{Dot, LockFloor, OpenError, OpeningId, ReplayError, VersionVector};
use crate::storage::{Checks, EntryHash, Envelope, OpeningMark, Store, TakeBack, UnsealError, unseal};

/// Something read as not here, as it was changed or doesn't follow what is before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakenBack {
    /// What.
    pub what: TakeBack,
    /// The first step or lock entry of it, and why it could not be read, if that is why.
    first: (Dot, Option<UnsealError>),
}

impl TakenBack {
    /// It as an error, for a store in which nothing may be out of place.
    pub(super) fn into_error<E>(self) -> OpenError<E> {
        match self.first {
            (step, Some(error)) => OpenError::Unseal { step, error },
            (step, None) => OpenError::Replay(ReplayError { step }),
        }
    }
}

/// The steps, or the lock entries, of a store, gone through in its order.
struct Stream<T> {
    /// What stands on those that follow the one before them in their opening, by opening, each with its place in the store and itself.
    fitting: BTreeMap<OpeningId, Vec<(usize, Envelope, T)>>,
    /// The first of each opening that doesn't, and why it could not be read, if that is why.
    misfits: BTreeMap<OpeningId, (Dot, Option<UnsealError>)>,
}

impl<T> Stream<T> {
    /// Goes through `entries`, each with its id, on which stands what `read` says. `marks` are what is known of their openings, and
    /// `from` how far each opening's were pruned.
    fn of(
        entries: Vec<(Dot, T)>,
        read: impl Fn(&T) -> Result<Envelope, UnsealError>,
        mut mark: impl FnMut(OpeningId) -> Option<EntryHash>,
        from: &VersionVector,
    ) -> Self {
        let mut stream = Self {
            fitting: BTreeMap::new(),
            misfits: BTreeMap::new(),
        };
        for (place, (id, entry)) in entries.into_iter().enumerate() {
            if stream.misfits.contains_key(&id.opening) || from.contains(id) {
                continue;
            }
            let fitting = stream.fitting.entry(id.opening).or_default();
            let before = fitting
                .last()
                .map(|(_, envelope, _)| (envelope.last.counter, envelope.hash));
            let before = before.or_else(|| Some((from.last(id.opening), mark(id.opening)?)));
            match (read(&entry), before) {
                (Ok(envelope), Some((last, hash)))
                    if envelope.id == id && id.counter == last + 1 && envelope.previous == hash =>
                {
                    fitting.push((place, envelope, entry));
                }
                (read, _) => {
                    stream.misfits.insert(id.opening, (id, read.err()));
                }
            }
        }
        stream
    }

    /// Takes back, from the last one on, what no signature vouches for.
    fn check_signatures(&mut self, is_signed: impl Fn(OpeningId, &T) -> bool) {
        for (&opening, fitting) in &mut self.fitting {
            while let Some((_, envelope, entry)) = fitting.last() {
                if is_signed(opening, entry) {
                    break;
                }
                self.misfits.insert(opening, (envelope.id, None));
                fitting.pop();
            }
        }
    }
}

/// A keeper, and what of its store it reads as not here.
pub type Checked<S> = (Keeper<S>, Vec<TakenBack>);

/// See [`Keeper::open_checked`].
pub(super) fn open<S: Store>(store: S, checks: Arc<dyn Checks>) -> Result<Checked<S>, OpenError<S::Error>> {
    let mut marks: BTreeMap<OpeningId, OpeningMark> = BTreeMap::new();
    let mut false_records = BTreeSet::new();
    for record in store.openings().map_err(OpenError::Store)? {
        match checks.opening(&record) {
            Some(mark) => drop(marks.insert(record.id, mark)),
            None => drop(false_records.insert(record.id)),
        }
    }
    let mark_of = |id: OpeningId| marks.get(&id).cloned().or_else(|| checks.without_record(id));
    let floor = store.lock_floor().map_err(OpenError::Store)?;
    let floor = floor.map(|bytes| unseal::<LockFloor>(&bytes)).transpose();
    let pruned = floor.map_err(OpenError::Floor)?.map(|floor| floor.version_vector);
    let pruned = pruned.unwrap_or_default();

    let everything = store.missing_from(&VersionVector::default());
    let everything = everything.map_err(OpenError::Store)?;
    let mut steps = Stream::of(
        everything.into_iter().map(|step| (step.id, step)).collect(),
        |step| checks.step(step),
        |id| mark_of(id).map(|mark| mark.hash),
        &VersionVector::default(),
    );
    steps.check_signatures(|id, step| mark_of(id).is_some_and(|mark| checks.is_step_signed(step, &mark)));
    let entries = store.locks().map_err(OpenError::Store)?;
    let mut locks = Stream::of(
        entries.into_iter().map(|entry| (entry.id, entry)).collect(),
        |entry| checks.lock(entry),
        |id| mark_of(id).map(|mark| mark.hash),
        &pruned,
    );
    locks.check_signatures(|id, entry| mark_of(id).is_some_and(|mark| checks.is_lock_signed(entry, &mark)));

    let taken_back = taken_back(&false_records, &steps.misfits, &locks.misfits);
    let mut keeper = Keeper::empty(store, checks);
    keeper.locks = pruned;
    keeper.openings = marks.into_iter().map(|(id, mark)| (id, Known::new(mark))).collect();
    let mut order: Vec<(usize, Envelope)> = steps
        .fitting
        .into_values()
        .flatten()
        .map(|(at, on, _)| (at, on))
        .collect();
    order.sort_unstable_by_key(|&(place, _)| place);
    for (_, envelope) in order {
        keeper.count(envelope);
    }
    for (_, envelope, _) in locks.fitting.into_values().flatten() {
        keeper.count_lock(envelope);
    }
    Ok((keeper, taken_back))
}

type Misfits = BTreeMap<OpeningId, (Dot, Option<UnsealError>)>;

/// What doesn't fit among the `records`, the `steps` and the `locks`, by opening.
fn taken_back(records: &BTreeSet<OpeningId>, steps: &Misfits, locks: &Misfits) -> Vec<TakenBack> {
    let with_entries = steps.keys().chain(locks.keys());
    let openings: BTreeSet<OpeningId> = records.iter().chain(with_entries).copied().collect();
    let of = |opening| {
        let (step, lock) = (steps.get(&opening), locks.get(&opening));
        let nothing_made = (Dot { opening, counter: 1 }, None);
        TakenBack {
            what: TakeBack {
                opening,
                record: records.contains(&opening),
                step: step.map(|(id, _)| id.counter),
                lock: lock.map(|(id, _)| id.counter),
            },
            first: step.or(lock).copied().unwrap_or(nothing_made),
        }
    };
    openings.into_iter().map(of).collect()
}

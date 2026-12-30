//! The keeper (D3265): keeps the steps and lock entries of a document in its store as they came, each once the one before
//! it in its opening is kept. It never reads what a step holds or follows, so a device that can't read the document keeps and
//! passes on the same as one that can. What is kept is delivered by the replica, when it can be.
//!
//! It checks what can be checked without reading (D3196): an opening's record is here, the opening signed the step or lock entry, and
//! that names the hash of the one before it. What doesn't fit is passed over.

mod opening;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::{
    Checks, CoverLine, DroppedForGood, DroppedKeySlot, EntryHash, Envelope, OpeningMark, Plain, SealedEpochKeys,
    SealedKeySlot, SealedLock, SealedOpening, SealedPeopleRecord, SealedStep, Store, TakeBack, ToForget, UnsealError,
};
use crate::replication::{Dot, OpenError, OpeningId, VersionVector};

pub use opening::{Checked, TakenBack};

/// The store failed while something was kept: what was kept before stays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeepError<E> {
    /// The ids of what was kept before the store failed, in order.
    pub kept: Vec<Dot>,
    /// Why the store failed.
    pub error: E,
}

/// What went as openings were dropped for good.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Gone {
    /// The steps that were kept, each with how many had been kept before it.
    pub steps: Vec<(usize, Dot)>,
    /// The steps that waited.
    pub waiting: Vec<Dot>,
    /// The lock entries that waited.
    pub waiting_locks: Vec<Dot>,
}

/// What the keeper knows of an opening.
#[derive(Debug, Clone)]
struct Known {
    mark: OpeningMark,
    /// The hash its next step has to name.
    step: EntryHash,
    /// The hash its next lock entry has to name.
    lock: EntryHash,
}

impl Known {
    fn new(mark: OpeningMark) -> Self {
        let first = mark.hash;
        Self {
            mark,
            step: first,
            lock: first,
        }
    }
}

/// What waits for the one before it in its opening, by its dot and its hash: a false one never keeps the right one out.
type Waiting<T> = BTreeMap<(Dot, EntryHash), (Envelope, T)>;

/// What waits under the dot `id`.
fn waiting_at<T>(waiting: &Waiting<T>, id: Dot) -> impl Iterator<Item = &(Envelope, T)> {
    let (first, last) = ([0; 32], [u8::MAX; 32]);
    waiting.range((id, first)..=(id, last)).map(|(_, waits)| waits)
}

/// Drops what waits under the dot `id`, and says whether there was something.
fn drop_at<T>(waiting: &mut Waiting<T>, id: Dot) -> bool {
    let hashes: Vec<EntryHash> = waiting_at(waiting, id).map(|(envelope, _)| envelope.hash).collect();
    for &hash in &hashes {
        waiting.remove(&(id, hash));
    }
    !hashes.is_empty()
}

/// The store of a document, with how far it has the steps and the lock entries of each opening, and what waits in memory for
/// the one before it in its opening.
#[derive(Debug, Clone)]
pub struct Keeper<S> {
    store: S,
    checks: Arc<dyn Checks>,
    openings: BTreeMap<OpeningId, Known>,
    steps: VersionVector,
    /// What stands on each step kept, in the order kept.
    order: Vec<Envelope>,
    locks: VersionVector,
    waiting_steps: Waiting<SealedStep>,
    waiting_locks: Waiting<SealedLock>,
    /// The openings that signed something that doesn't follow what is kept: they made two different ones under one id.
    forked: BTreeSet<OpeningId>,
    /// Those dropped for good, as far as the store remembers them.
    dropped: BTreeSet<OpeningId>,
    /// What is still in the store and read as not here.
    not_here: Vec<TakeBack>,
    /// What stands on what the last call kept.
    just_kept: Vec<Envelope>,
    /// What waited and the last call dropped, as it doesn't fit.
    just_dropped: Vec<Dot>,
}

impl<S: Default> Default for Keeper<S> {
    fn default() -> Self {
        Self::empty(S::default(), Arc::new(Plain))
    }
}

impl<S> Keeper<S> {
    fn empty(store: S, checks: Arc<dyn Checks>) -> Self {
        Self {
            store,
            checks,
            openings: BTreeMap::new(),
            steps: VersionVector::default(),
            order: Vec::new(),
            locks: VersionVector::default(),
            waiting_steps: BTreeMap::new(),
            waiting_locks: BTreeMap::new(),
            forked: BTreeSet::new(),
            dropped: BTreeSet::new(),
            not_here: Vec::new(),
            just_kept: Vec::new(),
            just_dropped: Vec::new(),
        }
    }
}

impl<S: Store> Keeper<S> {
    /// The keeper of what `store` has, where nothing is signed. Of a step it reads what stands on it, of a lock entry only the id.
    ///
    /// # Errors
    ///
    /// When the store fails, or a step cannot be unsealed; when a step or lock entry comes before the one before it in its
    /// opening, or a second time.
    pub fn open(store: S) -> Result<Self, OpenError<S::Error>> {
        let (keeper, taken_back) = Self::open_checked(store, Arc::new(Plain))?;
        match taken_back.into_iter().next() {
            None => Ok(keeper),
            Some(first) => Err(first.into_error()),
        }
    }

    /// The keeper of what `store` has, checked by `checks`: every hash, and by signature the last step and the last lock entry of each
    /// opening, which vouch for all before them. Says from where on an opening is read as not here, as it was changed or doesn't fit:
    /// the store still has that until [`take_back`](Self::take_back).
    ///
    /// # Errors
    ///
    /// When the store fails, or how far its pruned lock entries went can't be read.
    pub fn open_checked(store: S, checks: Arc<dyn Checks>) -> Result<Checked<S>, OpenError<S::Error>> {
        opening::open(store, checks)
    }

    /// Makes the store forget what [`open_checked`](Self::open_checked) said is read as not here: others can send it again.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub fn take_back(&mut self, taken_back: &[TakenBack]) -> Result<(), S::Error> {
        for back in taken_back {
            self.store.take_back(&back.what)?;
            self.not_here.retain(|not_here| *not_here != back.what);
        }
        Ok(())
    }

    /// The steps kept, in the order kept, read from the store at once.
    pub(crate) fn sealed_steps(&self) -> Result<Vec<SealedStep>, S::Error> {
        let mut steps = self.store.missing_from(&VersionVector::default())?;
        for back in &self.not_here {
            let mut stays = back.stays_of_steps();
            steps.retain(|step| stays(step.id));
        }
        Ok(steps)
    }

    /// The lock entries kept and not pruned, in the order kept.
    pub(crate) fn sealed_locks(&self) -> Result<Vec<SealedLock>, S::Error> {
        let mut locks = self.store.locks()?;
        for back in &self.not_here {
            let mut stays = back.stays_of_locks();
            locks.retain(|entry| stays(entry.id));
        }
        Ok(locks)
    }

    /// Whether the last call kept that on which `envelope` stands: of several under one id, only one is.
    #[must_use]
    pub fn just_kept(&self, envelope: &Envelope) -> bool {
        self.just_kept.contains(envelope)
    }

    /// What is known of `opening`: its record is here, or needs none.
    fn known(&mut self, opening: OpeningId) -> Option<&mut Known> {
        if !self.openings.contains_key(&opening) {
            let mark = self
                .checks
                .without_record(opening)
                .filter(|_| !self.is_dropped(opening))?;
            self.openings.insert(opening, Known::new(mark));
        }
        self.openings.get_mut(&opening)
    }

    /// Whether `opening` was dropped for good: nothing of it is kept again.
    #[must_use]
    pub fn is_dropped(&self, opening: OpeningId) -> bool {
        self.dropped.contains(&opening)
    }

    /// Drops openings, with all they made, and people records for good (D3320), whether they are here or not. Returns what went.
    ///
    /// # Errors
    ///
    /// When the store fails: then nothing is dropped.
    pub fn drop_for_good(&mut self, dropped: &[DroppedForGood]) -> Result<Gone, S::Error> {
        self.store.drop_for_good(dropped)?;
        let openings: BTreeSet<OpeningId> = dropped
            .iter()
            .filter_map(|what| match what {
                DroppedForGood::Opening(opening) => Some(*opening),
                DroppedForGood::PeopleRecord(_) => None,
            })
            .collect();
        let goes = |id: Dot| openings.contains(&id.opening);
        let order = self.order.iter().enumerate();
        let steps = order.map(|(number, envelope)| (number, envelope.id));
        let gone = Gone {
            steps: steps.filter(|&(_, id)| goes(id)).collect(),
            waiting: self
                .waiting_steps
                .keys()
                .map(|&(id, _)| id)
                .filter(|&id| goes(id))
                .collect(),
            waiting_locks: self
                .waiting_locks
                .keys()
                .map(|&(id, _)| id)
                .filter(|&id| goes(id))
                .collect(),
        };
        self.order.retain(|envelope| !goes(envelope.id));
        self.waiting_steps.retain(|&(id, _), _| !goes(id));
        self.waiting_locks.retain(|&(id, _), _| !goes(id));
        for &opening in &openings {
            self.openings.remove(&opening);
            self.steps.forget(opening);
            self.locks.forget(opening);
            self.not_here.retain(|back| back.opening != opening);
        }
        self.dropped.extend(openings);
        Ok(gone)
    }

    /// Keeps the record of an opening, and says whether it is new and its opening signed it: one that is not is passed over, and so is one dropped for
    /// good.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub fn keep_opening(&mut self, record: SealedOpening) -> Result<bool, S::Error> {
        if self.openings.contains_key(&record.id) || self.is_dropped(record.id) {
            return Ok(false);
        }
        let Some(mark) = self.checks.opening(&record) else {
            return Ok(false);
        };
        let id = record.id;
        self.store.add_opening(record)?;
        self.openings.insert(id, Known::new(mark));
        Ok(true)
    }

    /// The records of the openings here, but those read as not here.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub fn openings(&self) -> Result<Vec<SealedOpening>, S::Error> {
        let mut records = self.store.openings()?;
        records.retain(|record| self.openings.contains_key(&record.id));
        Ok(records)
    }

    /// The hashes that the next step and the next lock entry of `opening` have to name; `None` while its record is not here.
    pub(crate) fn hashes_before(&mut self, opening: OpeningId) -> Option<(EntryHash, EntryHash)> {
        self.known(opening).map(|known| (known.step, known.lock))
    }

    /// Whether what `opening` made can be checked.
    #[must_use]
    pub fn knows_opening(&self, opening: OpeningId) -> bool {
        self.openings.contains_key(&opening) || self.checks.without_record(opening).is_some()
    }

    /// The openings that signed something that doesn't follow what is kept.
    #[must_use]
    pub fn forked(&self) -> &BTreeSet<OpeningId> {
        &self.forked
    }

    /// What stands on `sealed`, not checked yet.
    ///
    /// # Errors
    ///
    /// When it is no step.
    pub fn read_step(&self, sealed: &SealedStep) -> Result<Envelope, UnsealError> {
        self.checks.step(sealed)
    }

    /// What stands on `sealed`, not checked yet.
    ///
    /// # Errors
    ///
    /// When it is no lock entry.
    pub fn read_lock(&self, sealed: &SealedLock) -> Result<Envelope, UnsealError> {
        self.checks.lock(sealed)
    }

    /// Keeps `sealed`, on which `envelope` stands, and what waited for it. Returns the ids of what is kept now and was not
    /// before, in order: none when it waits for the step before it in its opening, is here already, or is passed over, as its opening's
    /// record is not here, the opening didn't sign it, or it doesn't follow the step before it.
    ///
    /// # Errors
    ///
    /// When the store fails: the step it failed on and those after it wait, and are tried again with the next step of the
    /// opening that comes, also one that is here already.
    pub fn keep_step(&mut self, envelope: Envelope, sealed: SealedStep) -> Result<Vec<Dot>, KeepError<S::Error>> {
        let opening = envelope.id.opening;
        let checks = Arc::clone(&self.checks);
        self.just_kept.clear();
        self.just_dropped.clear();
        if !self.steps.contains(envelope.id)
            && self
                .known(opening)
                .is_some_and(|known| checks.is_step_signed(&sealed, &known.mark))
        {
            let waits = self.waiting_steps.entry((envelope.id, envelope.hash));
            waits.or_insert((envelope, sealed));
        }
        let mut kept = Vec::new();
        while let Some(known) = self.openings.get(&opening) {
            let counter = self.steps.last(opening).saturating_add(1);
            let next = Dot { opening, counter };
            let follows = |(envelope, _): &&(Envelope, SealedStep)| envelope.previous == known.step;
            let Some((envelope, sealed)) = waiting_at(&self.waiting_steps, next).find(follows) else {
                if drop_at(&mut self.waiting_steps, next) {
                    self.forked.insert(opening);
                    self.just_dropped.push(next);
                }
                break;
            };
            let envelope = *envelope;
            if let Err(error) = self.store.append(sealed.clone()) {
                return Err(KeepError { kept, error });
            }
            drop_at(&mut self.waiting_steps, next);
            self.count(envelope);
            self.just_kept.push(envelope);
            kept.push(envelope.id);
        }
        Ok(kept)
    }

    /// Keeps the lock entry `sealed`, on which `envelope` stands, and what waited for it, as [`Keeper::keep_step`] keeps a step.
    ///
    /// # Errors
    ///
    /// As [`Keeper::keep_step`].
    pub fn keep_lock(&mut self, envelope: Envelope, sealed: SealedLock) -> Result<Vec<Dot>, KeepError<S::Error>> {
        let opening = envelope.id.opening;
        let checks = Arc::clone(&self.checks);
        self.just_kept.clear();
        self.just_dropped.clear();
        if !self.locks.contains(envelope.id)
            && self
                .known(opening)
                .is_some_and(|known| checks.is_lock_signed(&sealed, &known.mark))
        {
            let waits = self.waiting_locks.entry((envelope.id, envelope.hash));
            waits.or_insert((envelope, sealed));
        }
        let mut kept = Vec::new();
        while let Some(known) = self.openings.get(&opening) {
            let counter = self.locks.last(opening).saturating_add(1);
            let next = Dot { opening, counter };
            let follows = |(envelope, _): &&(Envelope, SealedLock)| envelope.previous == known.lock;
            let Some((envelope, sealed)) = waiting_at(&self.waiting_locks, next).find(follows) else {
                if drop_at(&mut self.waiting_locks, next) {
                    self.forked.insert(opening);
                    self.just_dropped.push(next);
                }
                break;
            };
            let envelope = *envelope;
            if let Err(error) = self.store.append_lock(sealed.clone()) {
                return Err(KeepError { kept, error });
            }
            drop_at(&mut self.waiting_locks, next);
            self.count_lock(envelope);
            self.just_kept.push(envelope);
            kept.push(envelope.id);
        }
        Ok(kept)
    }

    /// Keeps a step made here, `sealed`, the next of its opening.
    pub(crate) fn keep_made(&mut self, envelope: Envelope, sealed: SealedStep) -> Result<(), S::Error> {
        self.store.append(sealed)?;
        self.count(envelope);
        Ok(())
    }

    /// Keeps a lock entry made here, `sealed`, the next of its opening.
    pub(crate) fn keep_made_lock(&mut self, envelope: Envelope, sealed: SealedLock) -> Result<(), S::Error> {
        self.store.append_lock(sealed)?;
        self.count_lock(envelope);
        Ok(())
    }

    /// The step on which `envelope` stands is kept.
    fn count(&mut self, envelope: Envelope) {
        if let Some(known) = self.known(envelope.id.opening) {
            known.step = envelope.hash;
        }
        self.steps.advance_to(envelope.last);
        self.order.push(envelope);
    }

    /// The lock entry on which `envelope` stands is kept.
    fn count_lock(&mut self, envelope: Envelope) {
        if let Some(known) = self.known(envelope.id.opening) {
            known.lock = envelope.hash;
        }
        self.locks.advance_to(envelope.id);
    }

    /// The ids of what waited and the last call dropped, as it doesn't follow what is kept.
    #[must_use]
    pub fn just_dropped(&self) -> &[Dot] {
        &self.just_dropped
    }

    /// How many steps are kept.
    #[must_use]
    pub fn number_kept(&self) -> usize {
        self.order.len()
    }

    /// The ids of the steps kept, in the order kept, after the first `number` of them.
    pub fn kept_from(&self, number: usize) -> impl Iterator<Item = Dot> + '_ {
        self.order.iter().skip(number).map(|envelope| envelope.id)
    }

    /// How many steps were kept when it had the steps `steps`, which it once did.
    #[must_use]
    pub fn number_kept_at(&self, steps: &VersionVector) -> usize {
        let had = self.order.iter().filter(|envelope| steps.contains(envelope.last));
        had.count()
    }

    /// How far it had the steps of each opening when `number` steps were kept: as they stand in the store's order.
    #[must_use]
    pub fn steps_when(&self, number: usize) -> VersionVector {
        let first = self.order.iter().take(number);
        first.map(|envelope| envelope.last).collect()
    }

    /// The id of the step kept first: the document's creating step, if nothing came before it.
    #[must_use]
    pub fn first_step(&self) -> Option<Dot> {
        self.order.first().map(|envelope| envelope.id)
    }

    /// The id of the step kept last.
    #[must_use]
    pub fn last_step(&self) -> Option<Dot> {
        self.order.last().map(|envelope| envelope.id)
    }

    /// How far it has the steps of each opening.
    #[must_use]
    pub fn steps(&self) -> &VersionVector {
        &self.steps
    }

    /// How far it has the lock entries of each opening, pruned ones included.
    #[must_use]
    pub fn locks(&self) -> &VersionVector {
        &self.locks
    }

    /// Whether the step `id` waits for the one before it in its opening.
    #[must_use]
    pub fn is_waiting(&self, id: Dot) -> bool {
        waiting_at(&self.waiting_steps, id).next().is_some()
    }

    /// Whether the lock entry `id` waits for the one before it in its opening.
    #[must_use]
    pub fn is_lock_waiting(&self, id: Dot) -> bool {
        waiting_at(&self.waiting_locks, id).next().is_some()
    }

    /// Whether the step on which `envelope` stands waits, not only another under its id.
    #[must_use]
    pub fn waits(&self, envelope: &Envelope) -> bool {
        self.waiting_steps.contains_key(&(envelope.id, envelope.hash))
    }

    /// Whether the lock entry on which `envelope` stands waits, not only another under its id.
    #[must_use]
    pub fn lock_waits(&self, envelope: &Envelope) -> bool {
        self.waiting_locks.contains_key(&(envelope.id, envelope.hash))
    }

    /// How many steps wait for the one before them in their opening.
    #[must_use]
    pub fn waiting(&self) -> usize {
        self.waiting_steps.len()
    }

    /// How many lock entries wait for the one before them in their opening.
    #[must_use]
    pub fn locks_waiting(&self) -> usize {
        self.waiting_locks.len()
    }

    /// Drops the steps `waiting` that wait (D3163), each by its id and its hash, and says how many there were. Nothing dropped is kept, so another
    /// device's catch-up offers it again; a step kept, or not here, is passed over.
    pub fn drop_waiting(&mut self, waiting: &[(Dot, EntryHash)]) -> usize {
        let steps = &mut self.waiting_steps;
        waiting.iter().filter(|step| steps.remove(step).is_some()).count()
    }

    /// Drops the lock entries `waiting` that wait, as [`Keeper::drop_waiting`] drops steps.
    pub fn drop_waiting_locks(&mut self, waiting: &[(Dot, EntryHash)]) -> usize {
        let locks = &mut self.waiting_locks;
        waiting.iter().filter(|entry| locks.remove(entry).is_some()).count()
    }

    /// Keeps a line with an epoch's keys, and says whether it is new (D3275). The kernel does not read it.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub fn add_epoch_keys(&mut self, keys: SealedEpochKeys) -> Result<bool, S::Error> {
        self.store.add_epoch_keys(keys)
    }

    /// Forgets some of the document's people, which may come again.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub fn forget_people(&mut self, forgotten: &ToForget) -> Result<(), S::Error> {
        self.store.forget_people(forgotten)
    }

    /// Keeps `cover` as the line everybody can read (D3277).
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub fn set_cover(&mut self, cover: &CoverLine) -> Result<(), S::Error> {
        self.store.set_cover(cover)
    }

    /// Keeps a people record, and says whether it is new (D3203). The kernel does not read it.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub fn add_people_record(&mut self, record: SealedPeopleRecord) -> Result<bool, S::Error> {
        self.store.add_people_record(record)
    }

    /// Keeps a key slot, and says whether it is new: not one that was dropped (D3203).
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub fn add_key_slot(&mut self, slot: SealedKeySlot) -> Result<bool, S::Error> {
        self.store.add_key_slot(slot)
    }

    /// Drops key slots, for good (D3203).
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub fn drop_key_slots(&mut self, dropped: &[DroppedKeySlot]) -> Result<(), S::Error> {
        self.store.drop_key_slots(dropped)
    }

    /// The store it keeps everything in.
    #[must_use]
    pub fn store(&self) -> &S {
        &self.store
    }

    /// The store, for what is no step and no lock entry.
    pub(crate) fn store_mut(&mut self) -> &mut S {
        &mut self.store
    }
}

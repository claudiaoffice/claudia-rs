//! The keeper (D3265): keeps the steps and lock entries of a document in its store as they came, each once the one before
//! it in its opening is kept. It never reads what a step holds or follows, so a device that can't read the document keeps and
//! passes on the same as one that can. What is kept is delivered by the replica, when it can be.

use std::collections::BTreeMap;

use super::{SealedLock, SealedStep, Store, UnsealError};
use crate::replication::{Dot, Primitives, Step, VersionVector};

/// What the keeper has to know of a step, and all it may: which dots it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepEnvelope {
    /// The step's id, its first dot.
    pub id: Dot,
    /// Its last dot.
    pub last: Dot,
}

impl StepEnvelope {
    /// What stands on `sealed`. Until steps are encrypted, it is worked out from the step itself.
    ///
    /// # Errors
    ///
    /// As [`SealedStep::unseal`].
    pub fn read(sealed: &SealedStep) -> Result<Self, UnsealError> {
        Ok(Self::of(&sealed.unseal()?))
    }

    /// What stands on `step` once it is sealed.
    pub(crate) fn of(step: &Step<Primitives>) -> Self {
        Self {
            id: step.id,
            last: step.last(),
        }
    }
}

/// The store failed while something was kept: what was kept before stays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeepError<E> {
    /// The ids of what was kept before the store failed, in order.
    pub kept: Vec<Dot>,
    /// Why the store failed.
    pub error: E,
}

/// The store of a document, with how far it has the steps and the lock entries of each opening, and what waits in memory for
/// the one before it in its opening.
#[derive(Debug, Clone, Default)]
pub struct Keeper<S> {
    store: S,
    steps: VersionVector,
    /// What stands on each step kept, in the order kept.
    order: Vec<StepEnvelope>,
    locks: VersionVector,
    waiting_steps: BTreeMap<Dot, (StepEnvelope, SealedStep)>,
    waiting_locks: BTreeMap<Dot, SealedLock>,
}

impl<S: Store> Keeper<S> {
    /// The keeper of `store`, which has the steps on which `order` stands, in its order, and the lock entries `locks` counts.
    pub(crate) fn new(store: S, order: Vec<StepEnvelope>, locks: VersionVector) -> Self {
        Self {
            store,
            steps: order.iter().map(|envelope| envelope.last).collect(),
            order,
            locks,
            waiting_steps: BTreeMap::new(),
            waiting_locks: BTreeMap::new(),
        }
    }

    /// Keeps `sealed`, on which `envelope` stands, and what waited for it. Returns the ids of what is kept now and was not
    /// before, in order: none when it waits for the step before it in its opening, or is here already.
    ///
    /// # Errors
    ///
    /// When the store fails: the step it failed on and those after it wait, and are tried again with the next step of the
    /// opening that comes, also one that is here already.
    pub fn keep_step(&mut self, envelope: StepEnvelope, sealed: SealedStep) -> Result<Vec<Dot>, KeepError<S::Error>> {
        let opening = envelope.id.opening;
        if !self.steps.contains(envelope.id) {
            self.waiting_steps.entry(envelope.id).or_insert((envelope, sealed));
        }
        let mut kept = Vec::new();
        loop {
            let counter = self.steps.last(opening).saturating_add(1);
            let Some((envelope, sealed)) = self.waiting_steps.get(&Dot { opening, counter }) else {
                return Ok(kept);
            };
            let envelope = *envelope;
            if let Err(error) = self.store.append(sealed.clone()) {
                return Err(KeepError { kept, error });
            }
            self.waiting_steps.remove(&envelope.id);
            self.count(envelope);
            kept.push(envelope.id);
        }
    }

    /// Keeps the lock entry `sealed`, and what waited for it, as [`Keeper::keep_step`] keeps a step.
    ///
    /// # Errors
    ///
    /// As [`Keeper::keep_step`].
    pub fn keep_lock(&mut self, sealed: SealedLock) -> Result<Vec<Dot>, KeepError<S::Error>> {
        let opening = sealed.id.opening;
        if !self.locks.contains(sealed.id) {
            self.waiting_locks.entry(sealed.id).or_insert(sealed);
        }
        let mut kept = Vec::new();
        loop {
            let counter = self.locks.last(opening).saturating_add(1);
            let Some(sealed) = self.waiting_locks.get(&Dot { opening, counter }) else {
                return Ok(kept);
            };
            let id = sealed.id;
            if let Err(error) = self.store.append_lock(sealed.clone()) {
                return Err(KeepError { kept, error });
            }
            self.waiting_locks.remove(&id);
            self.locks.advance_to(id);
            kept.push(id);
        }
    }

    /// Keeps a step made here, `sealed`, the next of its opening.
    pub(crate) fn keep_made(&mut self, envelope: StepEnvelope, sealed: SealedStep) -> Result<(), S::Error> {
        self.store.append(sealed)?;
        self.count(envelope);
        Ok(())
    }

    /// Keeps a lock entry made here, `sealed`, the next of its opening.
    pub(crate) fn keep_made_lock(&mut self, sealed: SealedLock) -> Result<(), S::Error> {
        let id = sealed.id;
        self.store.append_lock(sealed)?;
        self.locks.advance_to(id);
        Ok(())
    }

    /// The step on which `envelope` stands is kept.
    fn count(&mut self, envelope: StepEnvelope) {
        self.steps.advance_to(envelope.last);
        self.order.push(envelope);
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
        self.waiting_steps.contains_key(&id)
    }

    /// Whether the lock entry `id` waits for the one before it in its opening.
    #[must_use]
    pub fn is_lock_waiting(&self, id: Dot) -> bool {
        self.waiting_locks.contains_key(&id)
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

    /// Drops the steps `ids` that wait (D3163), and says how many there were. Nothing dropped is kept, so another device's
    /// catch-up offers it again; a step kept, or not here, is passed over.
    pub fn drop_waiting(&mut self, ids: &[Dot]) -> usize {
        ids.iter().filter(|id| self.waiting_steps.remove(id).is_some()).count()
    }

    /// Drops the lock entries `ids` that wait, as [`Keeper::drop_waiting`] drops steps.
    pub fn drop_waiting_locks(&mut self, ids: &[Dot]) -> usize {
        ids.iter().filter(|id| self.waiting_locks.remove(id).is_some()).count()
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

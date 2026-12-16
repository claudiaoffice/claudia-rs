//! A replica: a history, the content its steps make, and the store that keeps them.

use std::collections::BTreeSet;

use super::branches::Branches;
use super::undo::inverse;
use super::{
    AuthorId, Branch, BranchView, Content, DeviceId, Dot, Footprint, History, Primitives, ReplayError, Rights, Stacks,
    Step, VersionVector,
};
use crate::storage::{BlobAddress, MemoryStore, SealedStep, Store, UnsealError};

/// One device's replica of a document (glossary: replica), as far as M1 has built it: its history, its branches with
/// the content their applied steps make, and the store it keeps its steps in. Every step is stored before it is
/// delivered, and is applied to the branches it joins when it is delivered; applying always succeeds and gives the
/// same result on every replica (D3023).
///
/// Which branch each person is on is the host's to keep, not the replica's: switching makes no step (D3036), and a
/// branch is named to [`Replica::make_on`] and [`Replica::branch`]. A branch left behind stays in the history.
///
/// A store failure means the step did not happen (D3050): the replica stays as it was, and the device's next step
/// takes the counter the failed one would have had.
#[derive(Debug, Clone)]
pub struct Replica<S = MemoryStore> {
    history: History<Primitives>,
    branches: Branches,
    store: S,
}

impl Replica {
    /// An empty replica on `device` that keeps its steps in memory only.
    #[must_use]
    pub fn new(device: DeviceId) -> Self {
        Self {
            history: History::new(device),
            branches: Branches::default(),
            store: MemoryStore::default(),
        }
    }
}

impl<S: Store> Replica<S> {
    /// The replica on `device` that the steps in `store` make, replayed in the order they were stored, each checked by
    /// `rights` as when it was first delivered (D3042). An empty store gives an empty replica. Opening reads every
    /// step once (core.md: opening is linear).
    ///
    /// # Errors
    ///
    /// When the store fails, or a step cannot be unsealed or replayed; the error names the step.
    pub fn open(device: DeviceId, store: S, rights: &impl Rights<Primitives>) -> Result<Self, OpenError<S::Error>> {
        let sealed = store
            .missing_from(&VersionVector::default())
            .map_err(OpenError::Store)?;
        let mut steps = Vec::with_capacity(sealed.len());
        for sealed in sealed {
            let step = sealed
                .unseal()
                .map_err(|error| OpenError::Unseal { step: sealed.id, error })?;
            steps.push(step);
        }
        let history = History::replay(device, steps, rights).map_err(OpenError::Replay)?;
        let mut branches = Branches::default();
        branches.take_in(&history, 0);
        Ok(Self {
            history,
            branches,
            store,
        })
    }

    /// Makes a step of `primitives` on main, as [`Replica::make_on`] does.
    ///
    /// # Errors
    ///
    /// When the store fails; then the step did not happen.
    pub fn make(
        &mut self,
        author: AuthorId,
        time: u64,
        primitives: Primitives,
        rights: &impl Rights<Primitives>,
    ) -> Result<&Step<Primitives>, S::Error> {
        self.make_after(author, time, &Branch::Main, &[], primitives, None, rights)
    }

    /// Makes a step of `primitives`, checked before (D3023), on `branch`, after what it has seen; stores it, then
    /// delivers it as [`History::make`] does and applies it unless `rights` refuses it. The first step made on a
    /// branch not started yet starts it. Returns the step, to be sent to the others.
    ///
    /// # Errors
    ///
    /// When the store fails; then the step did not happen.
    pub fn make_on(
        &mut self,
        author: AuthorId,
        time: u64,
        branch: &Branch,
        primitives: Primitives,
        rights: &impl Rights<Primitives>,
    ) -> Result<&Step<Primitives>, S::Error> {
        self.make_after(author, time, branch, &[], primitives, None, rights)
    }

    /// Merges the branches `merged` into `branch` (glossary: merge): makes one step on `branch`, as
    /// [`Replica::make_on`] does, whose parents are the heads of `branch` and of each merged branch, so that it
    /// brings in every step they had seen. A merge is an edit like any other (P2P design, decision 21): it goes the
    /// way of every step made, where the locks of #1014 will hold it back. A removal held out of a branch is merged by
    /// repeating it in `primitives`, after the work it crossed (decision 14).
    ///
    /// # Errors
    ///
    /// When the store fails; then the step did not happen.
    #[expect(
        clippy::too_many_arguments,
        reason = "who makes the step and when, on which branch, merging which, what it holds and the rights check"
    )]
    pub fn merge(
        &mut self,
        author: AuthorId,
        time: u64,
        branch: &Branch,
        merged: &[Branch],
        primitives: Primitives,
        rights: &impl Rights<Primitives>,
    ) -> Result<&Step<Primitives>, S::Error> {
        self.make_after(author, time, branch, merged, primitives, None, rights)
    }

    /// The undo and redo stacks of `author` on `device` on `branch` (D3031), derived from the steps the branch holds.
    /// The branch is made from the history the first time it is read, as [`Replica::branch`] does.
    pub fn stacks(&mut self, branch: &Branch, author: AuthorId, device: DeviceId) -> Stacks {
        let view = self.branches.view(branch, &self.history);
        let steps = view.made_by(author, device).map(|number| &self.history.steps()[number]);
        Stacks::of(steps, &self.history)
    }

    /// Undoes the last step of `author` on this device on `branch` that is not undone (D3031): makes a new step on the
    /// branch that reverses it and names it, as [`Replica::make_on`] does. A batch is one step, so it is undone whole.
    ///
    /// # Errors
    ///
    /// When there is nothing to undo; when the undo would meet a colleague's step that the undone step had not seen
    /// (it would overwrite their work), which it names; or when the store fails. Then no step is made and the stacks
    /// stay as they were.
    pub fn undo(
        &mut self,
        author: AuthorId,
        time: u64,
        branch: &Branch,
        rights: &impl Rights<Primitives>,
    ) -> Result<&Step<Primitives>, UndoError<S::Error>> {
        let next = self.stacks(branch, author, self.history.device()).undo.last().copied();
        self.reverse(author, time, branch, next, rights)
    }

    /// Redoes the last undo of `author` on this device on `branch`: makes a new step that reverses the undo, as
    /// [`Replica::undo`] does. A new step done by the author clears what there is to redo.
    ///
    /// # Errors
    ///
    /// As [`Replica::undo`].
    pub fn redo(
        &mut self,
        author: AuthorId,
        time: u64,
        branch: &Branch,
        rights: &impl Rights<Primitives>,
    ) -> Result<&Step<Primitives>, UndoError<S::Error>> {
        let next = self.stacks(branch, author, self.history.device()).redo.last().copied();
        self.reverse(author, time, branch, next, rights)
    }

    /// Makes the step that reverses `reversed` on `branch`, unless it would meet a colleague's work.
    fn reverse(
        &mut self,
        author: AuthorId,
        time: u64,
        branch: &Branch,
        reversed: Option<Dot>,
        rights: &impl Rights<Primitives>,
    ) -> Result<&Step<Primitives>, UndoError<S::Error>> {
        let history = &self.history;
        let (reversed, number) = reversed
            .and_then(|id| Some((id, history.number_of(id)?)))
            .ok_or(UndoError::Nothing)?;
        let view = self.branches.view(branch, history);
        let applied = |id| {
            history
                .number_of(id)
                .filter(|&number| view.holds(number) && !history.is_refused(id))
                .map(|number| &history.steps()[number])
        };
        let primitives = inverse(&history.steps()[number], view.content(), applied);
        let meeting = self
            .branches
            .meeting(branch, number, &Footprint::of(&primitives), &self.history);
        if !meeting.is_empty() {
            return Err(UndoError::Refused { by: meeting });
        }
        self.make_after(author, time, branch, &[], primitives, Some(reversed), rights)
            .map_err(UndoError::Store)
    }

    /// Makes a step on `branch` after the heads of `branch` and of `merged`, reversing `undoes` if it is an undo,
    /// stores, delivers and applies it. Every step made goes this way, undos and merges included: the place for the
    /// pending check of #1014's locks.
    #[expect(
        clippy::too_many_arguments,
        reason = "who makes the step and when, on which branch, merging which, what it holds, what it undoes and the \
                  rights check"
    )]
    fn make_after(
        &mut self,
        author: AuthorId,
        time: u64,
        branch: &Branch,
        merged: &[Branch],
        primitives: Primitives,
        undoes: Option<Dot>,
        rights: &impl Rights<Primitives>,
    ) -> Result<&Step<Primitives>, S::Error> {
        let mut parents: BTreeSet<Dot> = BTreeSet::new();
        for heads_of in std::iter::once(branch).chain(merged) {
            parents.extend(self.branches.view(heads_of, &self.history).heads());
        }
        let step = self
            .history
            .next_step(author, time, primitives, parents.into_iter().collect(), undoes, |id| {
                branch.of_step_made(id)
            });
        self.store.append(SealedStep::seal(&step))?;
        let delivered = self.history.steps().len();
        self.history.deliver_checked(step, rights);
        self.branches.take_in(&self.history, delivered);
        Ok(&self.history.steps()[delivered])
    }

    /// Takes in a step from another replica as [`History::receive`] does, stores every step it delivers before
    /// delivering it, and applies those `rights` allows, in the order delivered. Returns the ids of the steps
    /// delivered.
    ///
    /// # Errors
    ///
    /// When the store fails: the step it failed on and those after it are not delivered and wait in the causal
    /// buffer; the steps delivered before it are delivered and applied, and named in the error.
    pub fn receive(
        &mut self,
        step: Step<Primitives>,
        rights: &impl Rights<Primitives>,
    ) -> Result<Vec<Dot>, ReceiveError<S::Error>> {
        let delivered = self.history.steps().len();
        let store = &mut self.store;
        let result = self
            .history
            .receive_persisted(step, rights, |step| store.append(SealedStep::seal(step)));
        self.branches.take_in(&self.history, delivered);
        result.map_err(|(delivered, error)| ReceiveError { delivered, error })
    }

    /// Keeps `bytes`, such as a picture, as a blob at `address`, the hash of its sealed bytes.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub fn put_blob(&mut self, address: BlobAddress, bytes: &[u8]) -> Result<(), S::Error> {
        self.store.put_blob(address, bytes)
    }

    /// The history of the replica.
    #[must_use]
    pub fn history(&self) -> &History<Primitives> {
        &self.history
    }

    /// The content of main: texts, id lists and registers.
    #[must_use]
    pub fn content(&self) -> &Content {
        self.main().content()
    }

    /// Main: its content, heads and crossed removals.
    #[must_use]
    pub fn main(&self) -> &BranchView {
        self.branches.main()
    }

    /// The branch `branch`: its content, heads and crossed removals. The first time a branch other than main is
    /// asked for, it is made from the history (linear in it); from then on it is kept up to date as steps come.
    pub fn branch(&mut self, branch: &Branch) -> &BranchView {
        self.branches.view(branch, &self.history)
    }

    /// Whether `others` went on: whether it holds a step that `branch` has not seen (D3027). When a device meets the
    /// others again, the host asks it of main and the branch its offline work is on, after receiving what they have:
    /// if main did not go on, merging the branch joins main as it is; if it did, the branch is one to merge. Asked of a
    /// branch and main, it tells whether the branch has anything main has not. Each branch is made from the history
    /// the first time it is asked for, as [`Replica::branch`] does.
    pub fn went_on(&mut self, branch: &Branch, others: &Branch) -> bool {
        self.branches.went_on(branch, others, &self.history)
    }

    /// The store the replica keeps its steps in, to read what another replica is missing, or a blob.
    #[must_use]
    pub fn store(&self) -> &S {
        &self.store
    }
}

/// Why an undo or a redo made no step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoError<E> {
    /// There is nothing to undo, or to redo.
    Nothing,
    /// It would meet the work of colleagues (D3031): the steps named, which the step it reverses had not seen.
    Refused {
        /// The steps it would meet.
        by: BTreeSet<Dot>,
    },
    /// The store failed.
    Store(E),
}

impl<E: std::fmt::Display> std::fmt::Display for UndoError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Nothing => write!(formatter, "there is nothing to undo or redo"),
            Self::Refused { by } => write!(formatter, "it would overwrite the work of the steps {by:?}"),
            Self::Store(error) => write!(formatter, "the store failed: {error}"),
        }
    }
}

impl<E: std::error::Error> std::error::Error for UndoError<E> {}

/// Why a replica could not be opened from its store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenError<E> {
    /// The store failed.
    Store(E),
    /// A stored step could not be unsealed.
    Unseal {
        /// The id the step is stored under.
        step: Dot,
        /// Why.
        error: UnsealError,
    },
    /// A stored step comes before a step it follows, or twice.
    Replay(ReplayError),
}

impl<E: std::fmt::Display> std::fmt::Display for OpenError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Store(error) => write!(formatter, "the store failed: {error}"),
            Self::Unseal { step, error } => write!(formatter, "step {step:?} could not be unsealed: {error}"),
            Self::Replay(error) => error.fmt(formatter),
        }
    }
}

impl<E: std::error::Error> std::error::Error for OpenError<E> {}

/// The store failed while a received step was delivered. The steps delivered before the failure stay delivered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiveError<E> {
    /// The ids of the steps delivered before the store failed, in order.
    pub delivered: Vec<Dot>,
    /// Why the store failed.
    pub error: E,
}

impl<E: std::fmt::Display> std::fmt::Display for ReceiveError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "the store failed while receiving a step: {}", self.error)
    }
}

impl<E: std::error::Error> std::error::Error for ReceiveError<E> {}

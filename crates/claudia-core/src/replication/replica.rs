//! A replica: a history, the content its steps make, the lock stream, and the store that keeps them.

mod errors;
mod locking;
mod sessions;

pub use errors::{EndError, MakeError, OpenError, ReceiveError, UndoError};
pub use locking::LockMark;
pub use sessions::{EndedSession, RecoverError, Recovered};

use super::locks::{LockFloor, Locks};
use super::replicated::Replicated;
use super::undelivered::Source;
use super::undo::Reversal;
use super::{
    AuthorBranchView, AuthorId, Branch, BranchView, Content, Dot, Footprint, History, LockEntry, OpeningId, Primitives,
    Rights, Stacks, Step, Undone, VersionVector,
};
use crate::storage::{BlobAddress, Envelope, KeepError, Keeper, MemoryStore, OverLimit, SealedStep, Store, unseal};

/// One device's replica of a document (glossary: replica), as far as M1 has built it: its history, its branches with
/// the content their applied steps make, and the keeper of the store it keeps its steps in. Every step is kept before it is
/// delivered, which it is once the steps it follows are (D3265), and is applied to the branches it joins when it is delivered; applying always succeeds and gives the
/// same result on every replica (D3023).
///
/// Which branch each person is on is the host's to keep, not the replica's: switching makes no step (D3036), and a
/// branch is named to [`Replica::make_on`] and [`Replica::branch`]. A branch left behind stays in the history.
///
/// A store failure means the step did not happen (D3050): the replica stays as it was, and the opening's next step
/// takes the counter the failed one would have had.
#[derive(Debug, Clone)]
pub struct Replica<S = MemoryStore> {
    replicated: Replicated,
    keeper: Keeper<S>,
}

impl Replica {
    /// An empty replica opened as `opening` that keeps its steps in memory only. It has no document until it makes the
    /// creating step with [`Replica::create`] or receives it (D3055).
    #[must_use]
    pub fn new(opening: OpeningId) -> Self {
        Self {
            replicated: Replicated::new(opening),
            keeper: Keeper::default(),
        }
    }
}

impl<S: Store> Replica<S> {
    /// The replica opened as `opening` (D3074) that the steps in `store` make, delivered in the order they were live,
    /// each checked by `rights` as when it was first delivered (D3042), with the lock stream it stored after its pruned
    /// entries (D3032). An empty store gives an empty replica. Opening reads every step and lock entry once (core.md:
    /// opening is linear).
    ///
    /// # Errors
    ///
    /// When the store fails, or a step or lock entry cannot be unsealed, or is out of place in its opening; the error names it.
    pub fn open(opening: OpeningId, store: S, rights: &impl Rights<Primitives>) -> Result<Self, OpenError<S::Error>> {
        Self::unlock(opening, Keeper::open(store)?, rights).map_err(|not_unlocked| not_unlocked.error)
    }

    /// The replica opened as `opening` of what `keeper` keeps, as [`Replica::open`] opens it: what a device does once it can
    /// read a document it kept unread. What waits in the keeper goes on waiting. [`Replica::into_keeper`] is the way back.
    ///
    /// # Errors
    ///
    /// As [`Replica::open`], with the keeper, which goes on keeping.
    pub fn unlock(
        opening: OpeningId,
        keeper: Keeper<S>,
        rights: &impl Rights<Primitives>,
    ) -> Result<Self, Box<NotUnlocked<S>>> {
        match Self::replicated_from(opening, &keeper, rights) {
            Ok(replicated) => Ok(Self { replicated, keeper }),
            Err(error) => Err(Box::new(NotUnlocked { keeper, error })),
        }
    }

    /// The keeper alone: what was read of the document is dropped, and what waits in the keeper stays.
    #[must_use]
    pub fn into_keeper(self) -> Keeper<S> {
        self.keeper
    }

    /// What `keeper` keeps, to be read and dropped again: a replica that keeps nothing there of what is done with it.
    ///
    /// # Errors
    ///
    /// As [`Replica::open`].
    pub fn to_read(keeper: &Keeper<S>, rights: &impl Rights<Primitives>) -> Result<Replica, OpenError<S::Error>> {
        // It makes nothing that anybody sees, so which opening it is does not matter.
        let replicated = Self::replicated_from(OpeningId::from_random(0), keeper, rights)?;
        Ok(Replica {
            replicated,
            keeper: Keeper::default(),
        })
    }

    /// What the steps and lock entries that `keeper` keeps make, opened as `opening`.
    fn replicated_from(
        opening: OpeningId,
        keeper: &Keeper<S>,
        rights: &impl Rights<Primitives>,
    ) -> Result<Replicated, OpenError<S::Error>> {
        let store = keeper.store();
        let mut sealed = store
            .missing_from(&VersionVector::default())
            .map_err(OpenError::Store)?;
        // What was taken back may still be there.
        sealed.retain(|sealed| keeper.steps().contains(sealed.id));
        let mut steps = Vec::with_capacity(sealed.len());
        for sealed in sealed {
            let step = sealed
                .unseal()
                .map_err(|error| OpenError::Unseal { step: sealed.id, error })?;
            steps.push(step);
        }
        let mut history = History::replay(opening, steps, rights).map_err(OpenError::Replay)?;
        history.hold_none();
        let locks = Self::open_locks(keeper, &history, rights)?;
        Ok(Replicated::open(history, locks))
    }

    /// The lock stream that `keeper` keeps, after `history`'s steps, counting its pruned entries as delivered.
    fn open_locks(
        keeper: &Keeper<S>,
        history: &History<Primitives>,
        rights: &impl Rights<Primitives>,
    ) -> Result<Locks, OpenError<S::Error>> {
        let store = keeper.store();
        let mut entries = Vec::new();
        for sealed in store.locks().map_err(OpenError::Store)? {
            if !keeper.locks().contains(sealed.id) {
                continue;
            }
            let entry = sealed
                .unseal()
                .map_err(|error| OpenError::Unseal { step: sealed.id, error })?;
            entries.push(entry);
        }
        let floor = match store.lock_floor().map_err(OpenError::Store)? {
            Some(bytes) => Some(unseal::<LockFloor>(&bytes).map_err(OpenError::Floor)?),
            None => None,
        };
        Locks::replay(entries, floor.as_ref(), history, rights).map_err(OpenError::Replay)
    }

    /// Creates the document (D3055): makes its creating step of `primitives`, after nothing, named by its own id,
    /// which names main and, in the kernel, the document. It is stored, then delivered checked by `rights` as every
    /// other replica will check it, and returned, to be sent to the others first: every later step comes after it.
    /// What a new document holds, such as the first paragraph break of a compose (D3045), is the domain's to lower.
    ///
    /// # Errors
    ///
    /// [`MakeError::HasDocument`] when a step is here already, delivered or waiting; when the
    /// store fails. Then no step is made.
    pub fn create(
        &mut self,
        author: AuthorId,
        time: u64,
        primitives: Primitives,
        rights: &impl Rights<Primitives>,
    ) -> Result<&Step<Primitives>, MakeError<S::Error>> {
        if self.keeper.waiting() > 0 {
            return Err(MakeError::HasDocument);
        }
        let step = self.replicated.creating_step(author, time, primitives)?;
        self.store_and_deliver(step, rights)
    }

    /// Makes a step of `primitives` on main, as [`Replica::make_on`] does.
    ///
    /// # Errors
    ///
    /// As [`Replica::make_on`].
    pub fn make(
        &mut self,
        author: AuthorId,
        time: u64,
        primitives: Primitives,
        rights: &impl Rights<Primitives>,
    ) -> Result<&Step<Primitives>, MakeError<S::Error>> {
        self.make_on(author, time, &Branch::Main, primitives, rights)
    }

    /// Makes a step of `primitives`, checked before (D3023), on `branch`, after what it has seen; stores it, then
    /// delivers it as [`History::make`] does and applies it unless `rights` refuses it. The first step made on a
    /// branch not started yet starts it. Returns the step, to be sent to the others.
    ///
    /// `time`, the author's clock, is also when the step is checked against the locks this replica knows: a step that
    /// touches a part someone else holds on the branch is refused (P2P design, decision 25), a whole batch for one held
    /// part; the claimant may edit, and a claim older than the longest session time
    /// ([`LockTimes`](super::LockTimes)) holds no more here.
    ///
    /// # Errors
    ///
    /// When it touches a held part; [`MakeError::NoDocument`] before the creating step is here;
    /// [`MakeError::Unstarted`] when the branch has no heads here; when the store fails. Then the step did not happen.
    pub fn make_on(
        &mut self,
        author: AuthorId,
        time: u64,
        branch: &Branch,
        primitives: Primitives,
        rights: &impl Rights<Primitives>,
    ) -> Result<&Step<Primitives>, MakeError<S::Error>> {
        self.replicated
            .check_free(author, time, branch, &[], &Footprint::of(&primitives))
            .map_err(|claim| MakeError::Held { claim })?;
        self.make_after(author, time, branch, &[], primitives, None, rights)
    }

    /// Merges the branches `merged` into `branch` (glossary: merge): makes one step on `branch`, as
    /// [`Replica::make_on`] does, whose parents are the heads of `branch` and of each merged branch, so that it
    /// brings in every step they had seen. A merge is an edit like any other (P2P design, decision 21): it waits for
    /// the locks on `branch`, the branch merged into, that its primitives or the steps it brings in touch; locks on the
    /// merged branches hold nothing back. A removal held out of a branch is merged by repeating it in `primitives`,
    /// after the work it crossed (decision 14).
    ///
    /// # Errors
    ///
    /// As [`Replica::make_on`].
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
    ) -> Result<&Step<Primitives>, MakeError<S::Error>> {
        self.replicated
            .check_free(author, time, branch, merged, &Footprint::of(&primitives))
            .map_err(|claim| MakeError::Held { claim })?;
        self.make_after(author, time, branch, merged, primitives, None, rights)
    }

    /// The undo and redo stacks of `author` in `opening` on `branch` (D3031, D3074), derived from the steps the branch
    /// holds. The branch is made from the history the first time it is read, as [`Replica::branch`] does.
    pub fn stacks(&mut self, branch: &Branch, author: AuthorId, opening: OpeningId) -> Stacks {
        self.replicated.stacks(branch, author, opening)
    }

    /// Undoes the last step of `author` in this opening on `branch` that is not undone and whose undo meets nothing
    /// (D3031, D3059): makes a new step on the branch that reverses it and names it, as [`Replica::make_on`] does. A
    /// batch is one step, so it is undone whole. A unit above it whose undo would meet work done since is passed over:
    /// it stays on the stack, and the result names it.
    ///
    /// # Errors
    ///
    /// When there is nothing to undo; when every unit is passed over, which are named; when someone else holds a part
    /// the unit to undo touches (core.md, "Undo"): it waits, and nothing beneath it is undone; or when the store
    /// fails. Then no step is made and the stacks stay as they were.
    pub fn undo(
        &mut self,
        author: AuthorId,
        time: u64,
        branch: &Branch,
        rights: &impl Rights<Primitives>,
    ) -> Result<Undone<'_>, UndoError<S::Error>> {
        let stack = self.stacks(branch, author, self.replicated.history().opening()).undo;
        self.reverse(author, time, branch, &stack, rights)
    }

    /// Redoes the last undo of `author` in this opening on `branch` whose redo meets nothing: makes a new step that
    /// reverses the undo, as [`Replica::undo`] does, passing over alike. A new step done by the author clears what
    /// there is to redo.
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
    ) -> Result<Undone<'_>, UndoError<S::Error>> {
        let stack = self.stacks(branch, author, self.replicated.history().opening()).redo;
        self.reverse(author, time, branch, &stack, rights)
    }

    /// Makes the step that reverses the topmost unit of `stack` whose reversal meets nothing on `branch`, passing over
    /// those above it.
    fn reverse(
        &mut self,
        author: AuthorId,
        time: u64,
        branch: &Branch,
        stack: &[Dot],
        rights: &impl Rights<Primitives>,
    ) -> Result<Undone<'_>, UndoError<S::Error>> {
        let Reversal {
            unit,
            primitives,
            passed_over,
        } = self.replicated.reversal(branch, stack)?;
        let footprint = Footprint::of(&primitives);
        self.replicated
            .check_free(author, time, branch, &[], &footprint)
            .map_err(|claim| UndoError::Held { claim })?;
        let step = self
            .make_after(author, time, branch, &[], primitives, Some(unit), rights)
            .map_err(|error| match error {
                MakeError::Store(error) => UndoError::Store(error),
                MakeError::Held { claim } => UndoError::Held { claim },
                MakeError::NotFound { id } => UndoError::NotFound { id },
                MakeError::Limit(over) => UndoError::Limit(over),
                // A branch with no heads, or a replica with no document, has no step applied to reverse.
                MakeError::NoDocument
                | MakeError::HasDocument
                | MakeError::Unstarted
                | MakeError::NotHeld
                | MakeError::Unclaimed => UndoError::Nothing,
            })?;
        Ok(Undone { step, passed_over })
    }

    /// Makes a step on `branch` after the heads of `branch` and of `merged`, reversing `undoes` if it is an undo,
    /// stores, delivers and applies it. Every step made goes this way, undos, merges and lock sessions' results
    /// included; all but a session's result are checked against the locks first. It fails as
    /// [`Replicated::next_step`] does, or when the store fails.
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
    ) -> Result<&Step<Primitives>, MakeError<S::Error>> {
        let step = self
            .replicated
            .next_step(author, time, branch, merged, primitives, undoes)?;
        self.store_and_deliver(step, rights)
    }

    /// Stores `step`, made here, then delivers and applies it unless `rights` refuses it; one larger sealed than other
    /// devices take is not made (D3163).
    fn store_and_deliver(
        &mut self,
        step: Step<Primitives>,
        rights: &impl Rights<Primitives>,
    ) -> Result<&Step<Primitives>, MakeError<S::Error>> {
        let sealed = SealedStep::seal(&step);
        OverLimit::check_bytes(sealed.bytes.len()).map_err(MakeError::Limit)?;
        self.keeper
            .keep_made(Envelope::of_step(&step), sealed)
            .map_err(MakeError::Store)?;
        Ok(self.replicated.deliver_made(step, rights))
    }

    /// Takes in a step from another replica, as [`Replica::receive_as_it_came`] does. Returns the ids of the steps delivered.
    ///
    /// # Errors
    ///
    /// When the store fails: see [`ReceiveError`].
    pub fn receive(
        &mut self,
        step: Step<Primitives>,
        rights: &impl Rights<Primitives>,
    ) -> Result<Vec<Dot>, ReceiveError<S::Error>> {
        let sealed = SealedStep::seal(&step);
        self.receive_as_it_came(step, sealed, rights)
            .map(|received| received.delivered)
    }

    /// Takes in `step` from another replica, which came as `sealed`: keeps it as it came, once the step before it in its opening
    /// is kept, then delivers every step whose parents are delivered, of several the first that was kept, and applies those
    /// `rights` allows (D3265). A step of this opening is passed over unless it can be delivered at once: nobody else makes
    /// any, and one that is kept and waits would take the id of the next step made here. So is one that follows a step of this
    /// opening that is not made yet.
    ///
    /// # Errors
    ///
    /// When the store fails: see [`ReceiveError`].
    pub fn receive_as_it_came(
        &mut self,
        step: Step<Primitives>,
        sealed: SealedStep,
        rights: &impl Rights<Primitives>,
    ) -> Result<Received, ReceiveError<S::Error>> {
        let of_this_opening = step.id.opening == self.replicated.history().opening();
        if of_this_opening && !self.replicated.can_deliver(&step)
            || self.replicated.names_what_is_not_made(&step.parents)
        {
            return Ok(Received::default());
        }
        let kept = self.keeper.keep_step(Envelope::of_step(&step), sealed);
        self.deliver_kept(kept, Came::Step(step), rights)
    }

    /// Delivers what can be, once `came` came and `kept` is what that kept.
    fn deliver_kept(
        &mut self,
        kept: Result<Vec<Dot>, KeepError<S::Error>>,
        came: Came,
        rights: &impl Rights<Primitives>,
    ) -> Result<Received, ReceiveError<S::Error>> {
        let (kept, not_kept) = match kept {
            Ok(kept) => (kept, None),
            Err(KeepError { kept, error }) => (kept, Some(error)),
        };
        let (steps, locks): (&[Dot], &[Dot]) = match came {
            Came::Step(_) => (&kept, &[]),
            Came::Lock(_) => (&[], &kept),
        };
        let mut source = Kept {
            store: self.keeper.store(),
            came: Some(came),
        };
        let (delivered, read) = self.replicated.receive_kept(steps, locks, rights, &mut source);
        let received = Received {
            kept,
            delivered: delivered.steps,
            locks_delivered: delivered.locks,
        };
        match not_kept.or(read.err()) {
            Some(error) => Err(ReceiveError { received, error }),
            None => Ok(received),
        }
    }

    /// Whether `step` would be delivered at once if it came now.
    #[must_use]
    pub fn can_deliver(&self, step: &Step<Primitives>) -> bool {
        self.replicated.can_deliver(step)
    }

    /// Judges every step, claim and release here again by `rights`, as when somebody of the document was confirmed or is out
    /// (D3197), and says whether one is refused now that was not, or the other way round. It happens in this opening: undo,
    /// what waits for others and the views in use stay. Linear in the history, once for each branch in use, and only when
    /// something changed.
    pub fn judge_again(&mut self, rights: &impl Rights<Primitives>) -> bool {
        self.replicated.judge_again(rights)
    }

    /// The keeper of the replica's store: what is kept, also when it is not delivered yet.
    #[must_use]
    pub fn keeper(&self) -> &Keeper<S> {
        &self.keeper
    }

    /// The keeper, to drop what waits in it.
    pub fn keeper_mut(&mut self) -> &mut Keeper<S> {
        &mut self.keeper
    }

    /// Keeps `bytes`, such as a picture, as a blob at `address`, the hash of its sealed bytes.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub fn put_blob(&mut self, address: BlobAddress, bytes: &[u8]) -> Result<(), S::Error> {
        self.keeper.store_mut().put_blob(address, bytes)
    }

    /// The history of the replica.
    #[must_use]
    pub fn history(&self) -> &History<Primitives> {
        self.replicated.history()
    }

    /// The content of main: texts, id lists and registers.
    #[must_use]
    pub fn content(&self) -> &Content {
        self.main().content()
    }

    /// Main: its content, heads and crossed removals.
    #[must_use]
    pub fn main(&self) -> &BranchView {
        self.replicated.main()
    }

    /// The branch `branch`: its content, heads and crossed removals. The first time a branch other than main is
    /// asked for, it is made from the history (linear in it); from then on it is kept up to date as steps come.
    pub fn branch(&mut self, branch: &Branch) -> &BranchView {
        self.replicated.branch(branch)
    }

    /// The history with the branch `branch`, as [`Replica::history`] and [`Replica::branch`] give them: read together,
    /// as by what lists the steps a branch shows.
    pub fn history_and_branch(&mut self, branch: &Branch) -> (&History<Primitives>, &BranchView) {
        self.replicated.history_and_branch(branch)
    }

    /// The branch `branch` as `author` sees it (Taiga #1117): its texts with the author's own steps that are hidden
    /// behind someone's claim shown, where they stand once the claim is released, and marked; everyone else's hidden
    /// as on the branch. What the author's windows draw, their own pending steps marked as waiting (glossary: pending
    /// step; D3120). Made from the history (linear in it) while the author has a hidden step there; otherwise it reads
    /// the branch as [`Replica::branch`] does.
    pub fn author_branch_view(&mut self, branch: &Branch, author: AuthorId) -> AuthorBranchView<'_> {
        self.replicated.author_view(branch, author)
    }

    /// Whether `others` went on: whether it holds a step that `branch` has not seen (D3027). When a device meets the
    /// others again, the host asks it of main and the branch its offline work is on, after receiving what they have:
    /// if main did not go on, merging the branch joins main as it is; if it did, the branch is one to merge. Asked of a
    /// branch and main, it tells whether the branch has anything main has not. Each branch is made from the history
    /// the first time it is asked for, as [`Replica::branch`] does.
    pub fn went_on(&mut self, branch: &Branch, others: &Branch) -> bool {
        self.replicated.went_on(branch, others)
    }

    /// The store the replica keeps its steps in, to read what another replica is missing, or a blob.
    #[must_use]
    pub fn store(&self) -> &S {
        self.keeper.store()
    }
}

/// Why a document could not be read, and the keeper that goes on keeping it.
#[derive(Debug)]
pub struct NotUnlocked<S: Store> {
    /// The keeper, as it was.
    pub keeper: Keeper<S>,
    /// Why.
    pub error: OpenError<S::Error>,
}

/// What taking in one step or lock entry did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Received {
    /// The ids of the steps, or of the lock entries when one was taken in, that are kept now and were not before, in order.
    pub kept: Vec<Dot>,
    /// The ids of the steps delivered, in order: steps kept long before may be among them.
    pub delivered: Vec<Dot>,
    /// The ids of the lock entries delivered, in order.
    pub locks_delivered: Vec<Dot>,
}

/// What was taken in.
enum Came {
    Step(Step<Primitives>),
    Lock(LockEntry),
}

/// What a store has, unsealed when it is delivered; what just came is not read again.
struct Kept<'a, S> {
    store: &'a S,
    came: Option<Came>,
}

impl<S: Store> Source<Step<Primitives>> for Kept<'_, S> {
    type Error = S::Error;

    fn take(&mut self, id: Dot) -> Result<Option<Step<Primitives>>, S::Error> {
        let just_came = |came: &mut Came| matches!(came, Came::Step(step) if step.id == id);
        if let Some(Came::Step(step)) = self.came.take_if(just_came) {
            return Ok(Some(step));
        }
        Ok(self.store.step(id)?.and_then(|sealed| sealed.unseal().ok()))
    }
}

impl<S: Store> Source<LockEntry> for Kept<'_, S> {
    type Error = S::Error;

    fn take(&mut self, id: Dot) -> Result<Option<LockEntry>, S::Error> {
        let just_came = |came: &mut Came| matches!(came, Came::Lock(entry) if entry.id == id);
        if let Some(Came::Lock(entry)) = self.came.take_if(just_came) {
            return Ok(Some(entry));
        }
        Ok(self.store.lock(id)?.and_then(|sealed| sealed.unseal().ok()))
    }
}

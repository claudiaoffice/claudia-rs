//! What a replica keeps of its document, delivered (D3050, D3056): the history with what waits, the lock stream,
//! the footprint index and the branch views, kept in step with each other.
//!
//! Every step and lock entry goes in through here, so that the views follow the history and the lock stream without
//! a caller having to remember how: a step delivered is taken into the index and the views; a lock entry delivered or
//! pruned raises the clock and makes again the views whose pending steps it changes; lock entries that waited for the
//! steps just delivered are delivered with them. Storing is the keeper's: what comes in here is stored.

mod branches;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use branches::{Branches, Undoing};

use super::branch::Steps;
use super::content::{NamedRange, named_ranges};
use super::locks::{Attempt, Locks, Prune, branch_of};
use super::undelivered::{Readiness, Source};
use super::undo::{Reversal, inverse};
use super::{
    Acknowledged, AllowAll, AuthorBranchView, AuthorId, Branch, BranchView, Dot, DotRange, Footprint, History, Key,
    LockEntry, LockKind, LockTimes, MakeError, OpeningId, PassedOver, Payload, Primitive, Primitives, Rights, Session,
    Stacks, Step, UndoError,
};
use crate::storage::OverLimit;

/// What was delivered at once, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Delivered {
    pub(crate) steps: Vec<Dot>,
    pub(crate) locks: Vec<Dot>,
}

/// What was delivered, and the error that ended it, if one did.
fn split<E>(result: Result<Vec<Dot>, (Vec<Dot>, E)>) -> (Vec<Dot>, Option<E>) {
    match result {
        Ok(delivered) => (delivered, None),
        Err((delivered, error)) => (delivered, Some(error)),
    }
}

/// The steps and lock entries one replica delivered, and the branch views they make, kept in step.
#[derive(Debug, Clone)]
pub(crate) struct Replicated {
    history: History<Primitives>,
    locks: Locks,
    branches: Branches,
    lock_times: LockTimes,
}

impl Replicated {
    /// Nothing delivered yet, opened as `opening`.
    pub(crate) fn new(opening: OpeningId) -> Self {
        Self::open(History::new(opening), Locks::default())
    }

    /// What `history` and `locks`, replayed from a store, make: the clock raised past every lock entry, and main's
    /// view built.
    pub(crate) fn open(mut history: History<Primitives>, locks: Locks) -> Self {
        history.witness(locks.lamport());
        let mut branches = Branches::default();
        branches.take_in(&history, &locks, 0);
        Self {
            history,
            locks,
            branches,
            lock_times: LockTimes::default(),
        }
    }

    /// The history: every step delivered, and which ones wait.
    pub(crate) fn history(&self) -> &History<Primitives> {
        &self.history
    }

    /// The lock stream, to read.
    pub(crate) fn locks(&self) -> &Locks {
        &self.locks
    }

    /// How long lock sessions last.
    pub(crate) fn lock_times(&self) -> LockTimes {
        self.lock_times
    }

    /// Sets how long lock sessions last (D3028).
    pub(crate) fn set_lock_times(&mut self, times: LockTimes) {
        self.lock_times = times;
    }

    /// Main's view.
    pub(crate) fn main(&self) -> &BranchView {
        self.branches.main()
    }

    /// `branch` as this replica keeps it: main as [`Branch::Main`], also when it is named by the creating step's id
    /// (D3055). Every branch handed in goes through here first, so that main is never kept under two names.
    pub(crate) fn resolve(&self, branch: &Branch) -> Branch {
        branch.resolved(self.history.creating_step())
    }

    /// Each of `branches`, resolved.
    fn resolve_all(&self, branches: &[Branch]) -> Vec<Branch> {
        branches.iter().map(|branch| self.resolve(branch)).collect()
    }

    /// The view of `branch`, built from the history the first time it is asked for, then kept up.
    pub(crate) fn branch(&mut self, branch: &Branch) -> &BranchView {
        let branch = self.resolve(branch);
        self.branches.view(&branch, &self.history, &self.locks)
    }

    /// The history, and the view of `branch` as [`Replicated::branch`] gives it.
    pub(crate) fn history_and_branch(&mut self, branch: &Branch) -> (&History<Primitives>, &BranchView) {
        let branch = self.resolve(branch);
        (&self.history, self.branches.view(&branch, &self.history, &self.locks))
    }

    /// `branch` as `author` sees it, their hidden steps shown (Taiga #1117).
    pub(crate) fn author_view(&mut self, branch: &Branch, author: AuthorId) -> AuthorBranchView<'_> {
        let branch = self.resolve(branch);
        self.branches.author_view(&branch, author, &self.history, &self.locks)
    }

    /// Whether `others` holds a step `branch` has not (D3027).
    pub(crate) fn went_on(&mut self, branch: &Branch, others: &Branch) -> bool {
        let (branch, others) = (self.resolve(branch), self.resolve(others));
        self.branches.went_on(&branch, &others, &self.history, &self.locks)
    }

    /// Whether `branch` has started and the next entry made on it would cover it: a claim covers the branch of its
    /// parents, which for a branch none of whose own steps is applied would be another, and for main before the
    /// creating step none.
    pub(crate) fn is_started(&mut self, branch: &Branch) -> bool {
        let branch = self.resolve(branch);
        !matches!(branch, Branch::From(_)) && branch_of(&self.heads(&branch), &self.history) == Some(branch)
    }

    /// Whether a step of `author` in this opening on `branch` at `now`, with `footprint`, merging `merged`, is free of
    /// others' locks; else the claim that refuses it (P2P design, decision 25). What a merge brings in is counted only
    /// if a claim asks.
    pub(crate) fn check_free(
        &mut self,
        author: AuthorId,
        now: u64,
        branch: &Branch,
        merged: &[Branch],
        footprint: &Footprint,
    ) -> Result<(), Dot> {
        let (branch, merged) = (&self.resolve(branch), &self.resolve_all(merged));
        let attempt = Attempt {
            claimant: (author, self.history.opening()),
            time: now,
            branch,
            footprint,
        };
        let longest = self.lock_times.longest;
        let (branches, history, locks) = (&mut self.branches, &self.history, &self.locks);
        let mut brought: Option<Vec<usize>> = None;
        let brought_touches = |held: &[DotRange]| {
            let brought = brought.get_or_insert_with(|| branches.bringing_in(branch, merged, history, locks));
            brought
                .iter()
                .any(|&number| branches.index().footprint(number).meets(held))
        };
        locks.refusing(&attempt, longest, brought_touches).map_or(Ok(()), Err)
    }

    /// The step this opening makes next of `primitives` on `branch`, after the heads of `branch` and of `merged`,
    /// reversing `undoes` if it is an undo; not delivered yet, so that it can be stored first. Every step but the
    /// creating step comes after another (D3055): a step that would come after nothing is not made.
    ///
    /// # Errors
    ///
    /// [`MakeError::NoDocument`] before the creating step is here; [`MakeError::Unstarted`] when `branch` and
    /// `merged` have no heads here, such as a branch named by an id none of whose steps is here;
    /// [`MakeError::NotFound`] when `primitives` name a character or an id that they do not hold, or replace a set
    /// that is no applied step of theirs (Taiga #1115).
    #[expect(
        clippy::too_many_arguments,
        reason = "who makes the step and when, on which branch, merging which, what it holds and what it undoes"
    )]
    pub(crate) fn next_step<E>(
        &mut self,
        author: AuthorId,
        time: u64,
        branch: &Branch,
        merged: &[Branch],
        primitives: Primitives,
        undoes: Option<Dot>,
    ) -> Result<Step<Primitives>, MakeError<E>> {
        let main = self.history.creating_step().ok_or(MakeError::NoDocument)?;
        let (branch, merged) = (self.resolve(branch), self.resolve_all(merged));
        let parents = self.branches.parents_of(&branch, &merged, &self.history, &self.locks);
        if parents.is_empty() {
            return Err(MakeError::Unstarted);
        }
        OverLimit::check_parents(parents.len()).map_err(MakeError::Limit)?;
        let first = self.history.next_id();
        let own = DotRange {
            opening: first.opening,
            first: first.counter,
            last: first.counter.saturating_add(u64::from(primitives.span().get()) - 1),
        };
        if let Some(id) = self.first_not_held(&branch, &merged, &primitives, own) {
            return Err(MakeError::NotFound { id });
        }
        Ok(self
            .history
            .next_step(author, time, primitives, parents.into_iter().collect(), undoes, |id| {
                branch.of_step_made(id, main)
            }))
    }

    /// The first id `primitives` name that neither `branch` nor any of `merged` holds, nor the step itself inserts, its
    /// dots being `own` (Taiga #1115): every id a step names is then created by a step in its parents' past or by
    /// itself, since the content of a branch is what its heads had seen, so no replica can receive the step before
    /// what it names. A character of a step hidden behind a claim is not held, though a step in the parents' past may
    /// have seen it: the replicas that hold the claim do not apply it.
    fn first_not_held(
        &mut self,
        branch: &Branch,
        merged: &[Branch],
        primitives: &Primitives,
        own: DotRange,
    ) -> Option<Dot> {
        let mut missing: Vec<(NamedRange<'_>, Dot)> = Vec::new();
        for (number, holder) in std::iter::once(branch).chain(merged).enumerate() {
            let content = self.branches.view(holder, &self.history, &self.locks).content();
            missing = if number == 0 {
                named_ranges(primitives)
                    .into_iter()
                    .filter(|named| !named.is_within(own))
                    .filter_map(|named| Some((named, content.first_missing(&named)?)))
                    .collect()
            } else {
                missing
                    .into_iter()
                    .filter(|(named, _)| content.first_missing(named).is_some())
                    .collect()
            };
        }
        missing
            .first()
            .map(|&(_, id)| id)
            .or_else(|| self.first_replaced_not_held(branch, merged, primitives))
    }

    /// The first set `primitives` replace that is no applied step of `branch` nor of any of `merged` (D3048, Taiga
    /// #1115): a set hidden behind a claim, refused, or not here. Replacing one would make the register read
    /// otherwise on a replica where it is applied, once its claim is released.
    fn first_replaced_not_held(&mut self, branch: &Branch, merged: &[Branch], primitives: &Primitives) -> Option<Dot> {
        let mut missing: Vec<Dot> = primitives
            .0
            .iter()
            .flat_map(|primitive| match primitive {
                Primitive::Set { replaces, .. } => replaces.as_slice(),
                _ => &[],
            })
            .copied()
            .collect();
        for holder in std::iter::once(branch).chain(merged) {
            let view = self.branches.view(holder, &self.history, &self.locks);
            let history = &self.history;
            let applied = |id: Dot| {
                history.number_of(id).is_some_and(|number| {
                    view.holds(number) && view.hidden_behind(number).is_none() && !history.is_refused(id)
                })
            };
            missing.retain(|&id| !applied(id));
        }
        missing.first().copied()
    }

    /// Makes `session` keep only what its branch holds, before its result is made (D3068, Taiga #1115): the kept
    /// characters its branch does not hold leave its locked text, and a character before its stretch that the branch
    /// does not hold gives way to the nearest one before it that the branch holds, or to the head of the text. Those
    /// are characters of steps hidden behind a claim since the session began, or not seen by the branch of a device
    /// apart (D3120). The result then names only what its parents had seen.
    ///
    /// # Errors
    ///
    /// The character before the stretch when no step delivered here holds it: not reached, since it was held when the
    /// session began.
    pub(crate) fn keep_held(&mut self, session: &mut Session) -> Result<(), Dot> {
        let branch = self.resolve(session.branch());
        let key = session.text().clone();
        let left = match session.before_stretch() {
            Some(left) if !self.holds(&branch, &key, left) => self.held_before(&branch, &key, left)?,
            left => left,
        };
        let text = self
            .branches
            .view(&branch, &self.history, &self.locks)
            .content()
            .text(&key);
        session.keep_only(|dot| text.is_some_and(|text| text.contains(dot)), left);
        Ok(())
    }

    /// Whether `branch` holds the character `dot` of the text `key`, visible or a tombstone.
    fn holds(&mut self, branch: &Branch, key: &Key, dot: Dot) -> bool {
        let content = self.branches.view(branch, &self.history, &self.locks).content();
        content.text(key).is_some_and(|text| text.contains(dot))
    }

    /// The nearest character before `dot` in the text `key` that `branch` holds, read in a view of every step
    /// delivered, hidden ones shown, made for this once: `dot` is not in `branch`. `None` when there is none, so that
    /// what went after `dot` goes at the head of the text; `dot` itself as the error when no step delivered here holds
    /// it, which is not reached.
    fn held_before(&mut self, branch: &Branch, key: &Key, dot: Dot) -> Result<Option<Dot>, Dot> {
        let steps = Steps {
            history: &self.history,
            index: self.branches.index(),
            locks: &self.locks,
        };
        // Every step's last dot, not the history's heads: a refused head passes on nothing it had seen.
        let every_step = self.history.steps().iter().map(Step::last).collect();
        let everything = BranchView::build(&Branch::From(every_step), &steps);
        let dots: Vec<Dot> = everything
            .content()
            .text(key)
            .ok_or(dot)?
            .elements()
            .map(|element| element.dot)
            .collect();
        let at = dots.iter().position(|&shown| shown == dot).ok_or(dot)?;
        let view = self.branches.view(branch, &self.history, &self.locks);
        let Some(text) = view.content().text(key) else {
            return Ok(None);
        };
        Ok(dots[..at].iter().rev().copied().find(|&before| text.contains(before)))
    }

    /// The creating step of `primitives` (D3055): after nothing, named by its own id, starting main; not delivered
    /// yet, so that it can be stored first.
    ///
    /// # Errors
    ///
    /// [`MakeError::HasDocument`] when a step is here already, delivered or waiting.
    pub(crate) fn creating_step<E>(
        &self,
        author: AuthorId,
        time: u64,
        primitives: Primitives,
    ) -> Result<Step<Primitives>, MakeError<E>> {
        if !self.history.steps().is_empty() || self.history.buffered() > 0 {
            return Err(MakeError::HasDocument);
        }
        Ok(self
            .history
            .next_step(author, time, primitives, Vec::new(), None, |id| id))
    }

    /// Delivers `step`, made here by [`Replicated::next_step`] and stored, checked by `rights`.
    pub(crate) fn deliver_made(
        &mut self,
        step: Step<Primitives>,
        rights: &impl Rights<Primitives>,
    ) -> &Step<Primitives> {
        let first = self.history.steps().len();
        self.history.deliver_checked(step, rights);
        self.follow_steps(first);
        &self.history.steps()[first]
    }

    /// Takes in the steps `steps` and the lock entries `locks`, which `source` has, and delivers every step that can be, checked
    /// by `rights`; then every lock entry that can be. When `source` fails, what was delivered before comes with the error.
    pub(crate) fn receive_kept<E>(
        &mut self,
        steps: &[Dot],
        locks: &[Dot],
        rights: &impl Rights<Primitives>,
        source: &mut (impl Source<Step<Primitives>, Error = E> + Source<LockEntry, Error = E>),
    ) -> (Delivered, Result<(), E>) {
        let first = self.history.steps().len();
        let (steps, failed) = split(self.history.receive_kept(steps, rights, source));
        self.follow_steps(first);
        if let Some(error) = failed {
            // The lock entries are looked at with the next one that comes.
            self.locks.came(locks);
            let locks = Vec::new();
            return (Delivered { steps, locks }, Err(error));
        }
        let (locks, failed) = split(self.locks.receive(locks, &self.history, rights, source));
        self.history.witness(self.locks.lamport());
        if !locks.is_empty() {
            self.branches.take_locks(&self.history, &self.locks);
        }
        (Delivered { steps, locks }, failed.map_or(Ok(()), Err))
    }

    /// It may be known now who opened what was not known: what waits for that is looked at again as the next come.
    pub(crate) fn openings_judged(&mut self, openings: &[OpeningId]) {
        self.history.openings_judged(openings);
        self.locks.openings_judged(openings);
    }

    /// What `openings` made is gone: nothing of it was delivered.
    pub(crate) fn openings_dropped(&mut self, openings: &BTreeSet<OpeningId>) {
        self.history.openings_dropped(openings);
        self.locks.openings_dropped(openings);
    }

    /// Whether one of `steps` is of this opening and not made yet. Nobody who follows the rules names one: this opening made
    /// what it names after what follows it, and a store would give another order than the one lived through.
    pub(crate) fn names_what_is_not_made(&self, steps: &[Dot]) -> bool {
        let own = |step: &&Dot| step.opening == self.history.opening();
        let mut own = steps.iter().filter(own);
        own.any(|&step| !self.history.version_vector().contains(step))
    }

    /// Whether the lock entry `claim` is of this opening and not made yet.
    pub(crate) fn is_claim_not_made(&self, claim: Dot) -> bool {
        claim.opening == self.history.opening() && !self.locks.floor().version_vector.contains(claim)
    }

    /// Whether `step` can be delivered now.
    pub(crate) fn can_deliver(&self, step: &Step<Primitives>) -> bool {
        self.history.readiness(step) == Readiness::Ready
    }

    /// Whether the lock entry `entry` can be delivered now.
    pub(crate) fn can_deliver_lock(&self, entry: &LockEntry) -> bool {
        self.locks.readiness(entry, &self.history) == Readiness::Ready
    }

    /// The steps from number `first` on were delivered: the views take them in, and the lock entries that wait for them are to
    /// be looked at.
    fn follow_steps(&mut self, first: usize) {
        self.branches.take_in(&self.history, &self.locks, first);
        for step in &self.history.steps()[first..] {
            self.locks.step_delivered(step.id, step.last());
        }
    }

    /// The lock entry this opening makes next of `kind` on `branch`, after its heads; not delivered yet, so that it can
    /// be stored first. It takes the next tick of the clock, stored or not.
    pub(crate) fn next_lock_entry(
        &mut self,
        author: AuthorId,
        time: u64,
        branch: &Branch,
        kind: LockKind,
    ) -> LockEntry {
        let branch = &self.resolve(branch);
        LockEntry {
            id: self.locks.next_id(self.history.opening()),
            author,
            time,
            parents: self.heads(branch),
            lamport: self.history.tick(),
            kind,
        }
    }

    /// Delivers `entry`, made here by [`Replicated::next_lock_entry`] and stored: whether who made it may is for the
    /// caller, who makes none for somebody who may not. Returns it, unless it is a release
    /// whose claim was pruned meanwhile: then it is counted and not kept.
    pub(crate) fn deliver_made_lock(&mut self, entry: LockEntry) -> Option<&LockEntry> {
        let id = entry.id;
        self.locks.deliver(entry, &self.history, &AllowAll);
        self.branches.take_locks(&self.history, &self.locks);
        self.locks.entry(id)
    }

    /// Judges every step and lock entry again by `rights`, and makes the views again when one is judged otherwise than before
    /// (D3197); says whether one was. What was delivered, what waits and the clock stay as they are.
    pub(crate) fn judge_again(&mut self, rights: &impl Rights<Primitives>) -> bool {
        let steps = self.history.judge_again(rights);
        let locks = self.locks.judge_again(rights);
        if steps || locks {
            self.branches.judge_again(&self.history, &self.locks);
        }
        steps || locks
    }

    /// The claims that can be pruned now, given what `members` acknowledged (D3032), and the entries to forget.
    pub(crate) fn prunable(&self, members: &[Acknowledged]) -> Prune {
        self.locks.prunable(members, &self.history, self.branches.index())
    }

    /// Forgets the claims `claims` and their releases, stored as pruned, and makes again the views they change.
    pub(crate) fn prune(&mut self, claims: &[Dot]) {
        self.locks.prune(claims);
        self.branches.take_locks(&self.history, &self.locks);
    }

    /// The undo and redo stacks of `author` in `opening` on `branch` (D3031, D3074).
    pub(crate) fn stacks(&mut self, branch: &Branch, author: AuthorId, opening: OpeningId) -> Stacks {
        let branch = self.resolve(branch);
        let view = self.branches.view(&branch, &self.history, &self.locks);
        let steps = view
            .made_by(author, opening)
            .map(|number| &self.history.steps()[number]);
        Stacks::of(steps, &self.history)
    }

    /// The topmost unit of `stack` whose reversal on `branch` meets nothing, with the primitives that reverse it, and
    /// the units above it passed over (D3031, D3059, D3071). A unit is passed over when its reversal would meet a
    /// colleague's step it had not seen, or a unit above it passed over too, which is still done. A unit hidden behind
    /// someone's claim waits for the release ([`UndoError::Held`]), and nothing beneath it is undone. Units of which nothing is
    /// on the branch, since a merge was refused, are not there to be undone.
    pub(crate) fn reversal<E>(&mut self, branch: &Branch, stack: &[Dot]) -> Result<Reversal, UndoError<E>> {
        let branch = &self.resolve(branch);
        let mut passed_over: Vec<PassedOver> = Vec::new();
        let mut still_done = BTreeSet::new();
        for (unit, number) in stack
            .iter()
            .rev()
            .filter_map(|&unit| Some((unit, self.history.number_of(unit)?)))
        {
            let history = &self.history;
            let view = self.branches.view(branch, history, &self.locks);
            // D3071: a unit someone's claim hides touches what the claim holds, so the undo waits for the release.
            if let Some(claim) = view.hidden_behind(number) {
                return Err(UndoError::Held { claim });
            }
            // The sets a set replaced stood when it was made (D3048), but may be refused since.
            let step = |id| {
                let step = history.number_of(id)?;
                Some((&history.steps()[step], view.holds(step) && !history.is_refused(id)))
            };
            let whole = inverse(&history.steps()[number], view.holds_out(number), view.content(), step);
            let does_nothing = whole.0.is_empty();
            let primitives = view.content().without_missing(whole);
            if primitives.0.is_empty() && !does_nothing {
                continue;
            }
            let undoing = Undoing {
                step: number,
                footprint: &Footprint::of(&primitives),
                still_done: &still_done,
            };
            let by = self.branches.meeting(branch, &undoing, history, &self.locks);
            if by.is_empty() {
                return Ok(Reversal {
                    unit,
                    primitives,
                    passed_over,
                });
            }
            still_done.insert(unit);
            passed_over.push(PassedOver { unit, by });
        }
        Err(if passed_over.is_empty() {
            UndoError::Nothing
        } else {
            UndoError::Refused { passed_over }
        })
    }

    /// The heads of `branch`.
    fn heads(&mut self, branch: &Branch) -> Vec<Dot> {
        self.branch(branch).heads().iter().copied().collect()
    }
}

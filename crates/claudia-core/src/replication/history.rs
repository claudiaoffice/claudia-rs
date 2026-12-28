//! A replica's history: the steps it has, made on its device or received, delivered in causal order.

use std::collections::{BTreeMap, BTreeSet};

use super::{AuthorId, Branch, Dot, LockEntry, OpeningId, Payload, Step, VersionVector};

/// The rights check on receipt (D3038): was the author allowed to make this step, or this claim or release? The step names
/// its author, its payload and, by its parents, its causal past. What is refused is kept and passed on but never applied,
/// the same on every replica. The answer may change, as the people of the document do: then everything is judged again
/// ([`Replica::judge_again`](super::Replica::judge_again), D3197).
pub trait Rights<P> {
    /// Whether `step` was allowed.
    fn allows(&self, step: &Step<P>) -> bool;

    /// Whether the claim or release `entry` was allowed: one refused holds nothing, or lets nothing go.
    fn allows_lock(&self, entry: &LockEntry) -> bool;

    /// Whether a cut-off (D3197) is about the opening that made `entry`: a claim made there holds nothing, unless its author
    /// released it there while that counted.
    fn is_cut_off(&self, _entry: &LockEntry) -> bool {
        false
    }
}

/// Allows everything: for tests, and for a document whose people are not known, as while it is locked (D3206).
#[derive(Debug, Clone, Copy, Default)]
pub struct AllowAll;

impl<P> Rights<P> for AllowAll {
    fn allows(&self, _step: &Step<P>) -> bool {
        true
    }

    fn allows_lock(&self, _entry: &LockEntry) -> bool {
        true
    }
}

/// A step that a replay found out of place: it came before a step it follows, or twice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReplayError {
    /// The step that could not be replayed.
    pub step: Dot,
}

impl std::fmt::Display for ReplayError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "step {:?} could not be replayed: it comes before a step it follows, or twice",
            self.step
        )
    }
}

impl std::error::Error for ReplayError {}

/// The steps one replica has of a document, in one opening: each delivered only after its parents, so in an order
/// that respects causality, whatever order they arrived in. A step that arrives before its parents waits in the
/// causal buffer; a step that is here already is ignored. The first step delivered is the document's creating step,
/// and every other step comes after it (D3055).
#[derive(Debug, Clone)]
pub struct History<P> {
    opening: OpeningId,
    delivered: Vec<Step<P>>,
    /// The number of each delivered step in `delivered`, by its last dot: the dot its followers name as a parent.
    numbers: BTreeMap<Dot, usize>,
    refused: BTreeSet<Dot>,
    version_vector: VersionVector,
    heads: BTreeSet<Dot>,
    lamport: u64,
    buffer: Vec<Step<P>>,
}

impl<P: Payload> History<P> {
    /// An empty history opened as `opening`.
    #[must_use]
    pub fn new(opening: OpeningId) -> Self {
        Self {
            opening,
            delivered: Vec::new(),
            numbers: BTreeMap::new(),
            refused: BTreeSet::new(),
            version_vector: VersionVector::default(),
            heads: BTreeSet::new(),
            lamport: 0,
            buffer: Vec::new(),
        }
    }

    /// The history opened as `opening` that `steps` make when delivered in the order given, each checked by `rights`: a
    /// history read back from storage. Unlike [`History::receive`] it holds nothing back.
    ///
    /// # Errors
    ///
    /// The first step that comes before a step it follows, or a second time.
    pub fn replay(
        opening: OpeningId,
        steps: impl IntoIterator<Item = Step<P>>,
        rights: &impl Rights<P>,
    ) -> Result<Self, ReplayError> {
        let mut history = Self::new(opening);
        for step in steps {
            if !history.is_ready(&step) {
                return Err(ReplayError { step: step.id });
            }
            history.deliver_checked(step, rights);
        }
        Ok(history)
    }

    /// Makes a step in this opening, after everything this replica has, on main, and delivers it checked by `rights`,
    /// as every other replica will (D3042): the creating step, a new document, when nothing is delivered yet, even if
    /// another document's steps wait (a replica refuses that: [`Replica::create`](super::Replica::create)). Its command was checked
    /// before (D3023); the step is returned so that it can be sent to the others. A replica with branches makes its
    /// steps with [`Replica::make`](super::Replica::make) instead, after what the branch has seen.
    pub fn make(&mut self, author: AuthorId, time: u64, payload: P, rights: &impl Rights<P>) -> &Step<P> {
        let parents = self.heads.iter().copied().collect();
        let main = self.creating_step();
        let step = self.next_step(author, time, payload, parents, None, |id| main.unwrap_or(id));
        self.deliver_checked(step, rights);
        &self.delivered[self.delivered.len() - 1]
    }

    /// The step this opening makes next of `payload` after `parents`, reversing `undoes` if it is an undo, on the
    /// branch `branch` gives for the step's id; not delivered yet.
    #[expect(
        clippy::too_many_arguments,
        reason = "who makes the step and when, what it holds, after what, what it undoes and on which branch"
    )]
    pub(crate) fn next_step(
        &self,
        author: AuthorId,
        time: u64,
        payload: P,
        parents: Vec<Dot>,
        undoes: Option<Dot>,
        branch: impl FnOnce(Dot) -> Dot,
    ) -> Step<P> {
        let id = self.next_id();
        Step {
            id,
            author,
            time,
            parents,
            branch: branch(id),
            undoes,
            // A peer's timestamp is taken unchecked (D3043): at the greatest value, the new step ties with it.
            lamport: self.lamport.saturating_add(1),
            payload,
        }
    }

    /// The id of the next step this opening makes.
    pub(crate) fn next_id(&self) -> Dot {
        Dot {
            opening: self.opening,
            counter: self.version_vector.last(self.opening) + 1,
        }
    }

    /// Takes in a step from another replica, checked by `rights`. Returns the ids of the steps delivered by it, in
    /// order: none when it has to wait for its parents or is here already, several when it frees steps that waited
    /// for it.
    pub fn receive(&mut self, step: Step<P>, rights: &impl Rights<P>) -> Vec<Dot> {
        let Ok(delivered) = self.receive_persisted(step, rights, |_| Ok::<(), std::convert::Infallible>(()));
        delivered
    }

    /// Takes in a step as [`History::receive`] does, calling `persist` on each step before it is delivered. When
    /// `persist` fails, that step is not delivered and stays in the causal buffer, as do the steps after it; the
    /// error comes back with the ids of the steps delivered before it.
    pub(crate) fn receive_persisted<E>(
        &mut self,
        step: Step<P>,
        rights: &impl Rights<P>,
        mut persist: impl FnMut(&Step<P>) -> Result<(), E>,
    ) -> Result<Vec<Dot>, (Vec<Dot>, E)> {
        // A step here already is not taken in again, but a step it frees is retried: one whose persisting failed.
        if !self.has(&step) {
            self.buffer.push(step);
        }
        let mut delivered = Vec::new();
        while let Some(index) = self.buffer.iter().position(|waiting| self.is_ready(waiting)) {
            if let Err(error) = persist(&self.buffer[index]) {
                return Err((delivered, error));
            }
            let step = self.buffer.remove(index);
            delivered.push(step.id);
            self.deliver_checked(step, rights);
        }
        Ok(delivered)
    }

    /// The id of the document's creating step (D3055), once it is delivered: the first step of the history, which
    /// names main. Every other step comes after it.
    #[must_use]
    pub fn creating_step(&self) -> Option<Dot> {
        self.delivered
            .first()
            .filter(|step| step.is_creating())
            .map(|step| step.id)
    }

    /// The branch `step` was made on: main when it names the creating step's id (D3055), else the branch its first
    /// step started.
    pub(crate) fn branch_of_step(&self, step: &Step<P>) -> Branch {
        if Some(step.branch) == self.creating_step() {
            Branch::Main
        } else {
            Branch::Id(step.branch)
        }
    }

    /// Whether the step `id` is delivered and is an undo: what reverses it is a redo.
    #[must_use]
    pub fn is_undo(&self, id: Dot) -> bool {
        self.number_of(id)
            .is_some_and(|number| self.delivered[number].undoes.is_some())
    }

    /// The steps delivered, in the order they were, refused ones included.
    #[must_use]
    pub fn steps(&self) -> &[Step<P>] {
        &self.delivered
    }

    /// The steps delivered and applied, in the order they were: all but the refused ones.
    pub fn applied(&self) -> impl Iterator<Item = &Step<P>> {
        self.delivered.iter().filter(|step| !self.refused.contains(&step.id))
    }

    /// The opening this history makes its steps in (D3074).
    #[must_use]
    pub fn opening(&self) -> OpeningId {
        self.opening
    }

    /// The number in [`History::steps`] of the delivered step whose id is `id`, as sets name the sets they replace
    /// and undos the steps they reverse.
    #[must_use]
    pub(crate) fn number_of(&self, id: Dot) -> Option<usize> {
        let (_, &number) = self.numbers.range(id..).next()?;
        (self.delivered[number].id == id).then_some(number)
    }

    /// The number in [`History::steps`] of the delivered step whose last dot is `dot`, as parents name steps. A parent
    /// that names another dot of a step, which no honest step does, is not followed, the same on every replica.
    #[must_use]
    pub(crate) fn number(&self, dot: Dot) -> Option<usize> {
        self.numbers.get(&dot).copied()
    }

    /// Whether the step `earlier` of [`History::steps`] is in the causal past of the step `later` of them by their parents: whether
    /// `later`'s author had seen it. Only the parents count, not the opening's previous step, which may be on another
    /// branch, nor what a refused step had seen. The walk passes over steps stamped before `earlier`, which cannot
    /// follow it.
    #[must_use]
    pub fn has_seen(&self, later: usize, earlier: usize) -> bool {
        let lamport = self.delivered[earlier].lamport;
        let mut walked = BTreeSet::new();
        let mut walking = vec![later];
        while let Some(number) = walking.pop() {
            if number == earlier {
                return true;
            }
            let step = &self.delivered[number];
            if step.lamport < lamport || !walked.insert(number) {
                continue;
            }
            walking.extend(self.seen_by(number));
        }
        false
    }

    /// The numbers of the delivered steps that step `number` names as parents. A refused step brings nothing in from
    /// another branch (D3042), so that a refused merge merges nothing; but what it had seen on its own branch, or on the one
    /// branch it started from, is seen by whoever built on it before it was refused (D3197).
    pub(crate) fn seen_by(&self, number: usize) -> impl Iterator<Item = usize> + '_ {
        let step = &self.delivered[number];
        let parents = || step.parents.iter().filter_map(|&parent| self.number(parent));
        let from = if step.branch == step.id {
            parents().next().map(|parent| self.delivered[parent].branch)
        } else {
            Some(step.branch)
        };
        let refused = self.refused.contains(&step.id);
        let brings_in_others = parents().any(|parent| Some(self.delivered[parent].branch) != from);
        // A branch started from several at once would merge them.
        let none = refused && step.branch == step.id && brings_in_others;
        parents().filter(move |&parent| !none && (!refused || Some(self.delivered[parent].branch) == from))
    }

    /// Judges every delivered step again by `rights` (D3197), and says whether one is refused now that was not, or the other
    /// way round. What was delivered, and in which order, stays.
    pub(crate) fn judge_again(&mut self, rights: &impl Rights<P>) -> bool {
        let refused: BTreeSet<Dot> = self
            .delivered
            .iter()
            .filter(|step| !rights.allows(step))
            .map(|step| step.id)
            .collect();
        let changed = refused != self.refused;
        self.refused = refused;
        changed
    }

    /// The numbers of the steps that step `number` brings in as a merge (P2P design, decision 21): those its parents
    /// had seen that its parents on its own branch had not, in the order delivered. None for a step whose parents are
    /// all on one branch, or a refused step. It walks the past of the parents: a merge is rare.
    pub(crate) fn brought_in(&self, number: usize) -> Vec<usize> {
        self.brought_in_by(self.seen_by(number), self.delivered[number].branch)
    }

    /// The numbers of the steps a step with the delivered steps `parents` as parents, made on the branch named `own`,
    /// brings in as a merge, counted as [`History::brought_in`] counts them once it is delivered: where a merge is
    /// made, its locks are checked against what every replica will count.
    pub(crate) fn brought_in_by(&self, parents: impl IntoIterator<Item = usize>, own: Dot) -> Vec<usize> {
        let parents: Vec<usize> = parents.into_iter().collect();
        let branch = |number: usize| self.delivered[number].branch;
        let branches: BTreeSet<Dot> = parents.iter().map(|&parent| branch(parent)).collect();
        if branches.len() < 2 {
            return Vec::new();
        }
        let on_own = parents.iter().copied().filter(|&parent| branch(parent) == own);
        let had = self.past(on_own);
        self.past(parents.iter().copied()).difference(&had).copied().collect()
    }

    /// The numbers of `from` and of every step they had seen, by parents.
    fn past(&self, from: impl Iterator<Item = usize>) -> BTreeSet<usize> {
        let mut past = BTreeSet::new();
        let mut walking: Vec<usize> = from.collect();
        while let Some(number) = walking.pop() {
            if past.insert(number) {
                walking.extend(self.seen_by(number));
            }
        }
        past
    }

    /// Raises the clock to `lamport`, the timestamp of a lock entry delivered or pruned (D3032): every step made later
    /// is stamped after it.
    pub(crate) fn witness(&mut self, lamport: u64) {
        self.lamport = self.lamport.max(lamport);
    }

    /// The next Lamport timestamp this opening stamps a step or lock entry with, and takes it.
    pub(crate) fn tick(&mut self) -> u64 {
        self.lamport = self.lamport.saturating_add(1);
        self.lamport
    }

    /// Whether the step `id` was delivered and refused by the rights check (D3042).
    #[must_use]
    pub fn is_refused(&self, id: Dot) -> bool {
        self.refused.contains(&id)
    }

    /// Whether the delivered step `number` is refused and would have brought in steps of another branch.
    pub(crate) fn is_refused_merge(&self, number: usize) -> bool {
        self.is_refused(self.delivered[number].id)
            && self.seen_by(number).count() < self.delivered[number].parents.len()
    }

    /// How far this replica has the steps of each opening.
    #[must_use]
    pub fn version_vector(&self) -> &VersionVector {
        &self.version_vector
    }

    /// The last dot of each step delivered that no other step delivered follows: the parents of the next step made.
    #[must_use]
    pub fn heads(&self) -> &BTreeSet<Dot> {
        &self.heads
    }

    /// How many steps wait in the causal buffer for their parents.
    #[must_use]
    pub fn buffered(&self) -> usize {
        self.buffer.len()
    }

    /// Whether the step whose id is `id` waits in the causal buffer.
    #[must_use]
    pub fn is_waiting(&self, id: Dot) -> bool {
        self.buffer.iter().any(|waiting| waiting.id == id)
    }

    /// Drops the steps named by `ids` that wait in the causal buffer (D3163), and says how many there were. A step
    /// dropped is taken in again when it comes again, as it was never delivered; one delivered or not here is passed
    /// over.
    pub fn drop_waiting(&mut self, ids: &[Dot]) -> usize {
        let ids: BTreeSet<Dot> = ids.iter().copied().collect();
        let waiting = self.buffer.len();
        self.buffer.retain(|step| !ids.contains(&step.id));
        waiting - self.buffer.len()
    }

    /// Whether `step` was delivered or waits already. A step whose first dot is taken counts as here, whole.
    fn has(&self, step: &Step<P>) -> bool {
        self.version_vector.contains(step.id) || self.is_waiting(step.id)
    }

    /// Whether `step` can be delivered now: it is the next step of its opening, and its parents are here. A step
    /// after nothing is ready only as the creating step of an empty history (D3055): two documents never mix, and
    /// which step is the creating step never depends on the order steps arrived in.
    fn is_ready(&self, step: &Step<P>) -> bool {
        let in_place = if step.parents.is_empty() {
            step.is_creating() && self.delivered.is_empty()
        } else {
            step.parents.iter().all(|&parent| self.version_vector.contains(parent))
        };
        in_place && step.id.counter == self.version_vector.last(step.id.opening) + 1
    }

    /// Delivers `step`, which is ready, checked by `rights`.
    pub(crate) fn deliver_checked(&mut self, step: Step<P>, rights: &impl Rights<P>) {
        let allowed = rights.allows(&step);
        let last = step.last();
        // The opening's previous step is followed even when a step does not name it (see `is_ready`).
        self.heads.remove(&Dot {
            opening: step.id.opening,
            counter: self.version_vector.last(step.id.opening),
        });
        self.version_vector.advance_to(last);
        for parent in &step.parents {
            self.heads.remove(parent);
        }
        self.heads.insert(last);
        self.lamport = self.lamport.max(step.lamport);
        if !allowed {
            self.refused.insert(step.id);
        }
        self.numbers.insert(last, self.delivered.len());
        self.delivered.push(step);
    }
}

#[cfg(test)]
mod tests;

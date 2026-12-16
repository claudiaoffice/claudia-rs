//! A branch and what it holds (D3036): the steps its heads have seen, by their parents, and the content they make.

use std::collections::{BTreeMap, BTreeSet};

use super::{AuthorId, Content, DeviceId, Dot, Footprint, History, Payload, Primitives, Step};

/// A branch of a document's history (glossary: branch), as a step is made on it or its content is read (D3036).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Branch {
    /// Main: the steps made on no other branch.
    Main,
    /// The branch named by the id of its first step: the steps made on it and what they had seen.
    Id(Dot),
    /// A branch not started yet, from these heads, such as a checkpoint being restored (P2P design, decision 20) or
    /// a removal that crossed someone's work ([`Branch::after`]): it holds what they had seen and themselves. The
    /// first step made on it starts it, and that step's id becomes its id.
    From(BTreeSet<Dot>),
}

impl Branch {
    /// The branch from `step`: what it had seen and itself. A crossed removal's branch is the one after it (D3058):
    /// no work it had not seen can enter it, so it holds the removal whole.
    #[must_use]
    pub fn after<P: Payload>(step: &Step<P>) -> Self {
        Self::From(BTreeSet::from([step.last()]))
    }

    /// Whether `step`, delivered, joins this branch by itself, bringing what it had seen.
    fn takes(&self, step: &Step<Primitives>) -> bool {
        match self {
            Self::Main => step.branch.is_none(),
            Self::Id(id) => step.branch == Some(*id),
            Self::From(heads) => heads.contains(&step.last()),
        }
    }

    /// The branch a step made on this one names: the step's own id for a branch it starts.
    pub(crate) fn of_step_made(&self, id: Dot) -> Option<Dot> {
        match self {
            Self::Main => None,
            Self::Id(branch) => Some(*branch),
            Self::From(_) => Some(id),
        }
    }
}

/// What a branch holds on a replica: its steps, its heads, the removals in it that crossed someone's work, and the
/// content its steps make with those removals held out (D3036). It is a function of the steps it holds, whatever
/// order they came in.
#[derive(Debug, Clone, Default)]
pub struct BranchView {
    /// The numbers of its steps in the history.
    steps: BTreeSet<usize>,
    /// The same, by the author and device that made them: what their undo stacks are made of (D3031).
    made_by: BTreeMap<(AuthorId, DeviceId), BTreeSet<usize>>,
    heads: BTreeSet<Dot>,
    /// The numbers of its crossed removals, whose `DeleteIds` it does not apply.
    held_out: BTreeSet<usize>,
    crossings: BTreeMap<Dot, BTreeSet<Dot>>,
    content: Content,
}

/// What a branch view reads of the replica: the history, and the footprint of every step delivered with an index of
/// the things they use and remove.
pub(crate) struct Steps<'a> {
    pub(crate) history: &'a History<Primitives>,
    pub(crate) footprints: &'a [Footprint],
    /// The steps that use each thing (writes or needs it, and do not remove it).
    pub(crate) users: &'a BTreeMap<Dot, Vec<usize>>,
    /// The steps that remove ids, by the first id of each range they remove.
    pub(crate) removers: &'a BTreeMap<Dot, Vec<usize>>,
}

impl BranchView {
    /// The view of `branch` built from every step delivered so far.
    pub(crate) fn build(branch: &Branch, steps: &Steps<'_>) -> Self {
        let mut view = Self::default();
        for (number, step) in steps.history.steps().iter().enumerate() {
            view.take(branch, number, step, steps);
        }
        view
    }

    /// Takes in the delivered step `number` if it joins `branch` by itself.
    pub(crate) fn take(&mut self, branch: &Branch, number: usize, step: &Step<Primitives>, steps: &Steps<'_>) {
        if branch.takes(step) {
            self.join(number, steps);
        }
    }

    /// Whether `other` holds a step this branch has not: whether it went on (D3027). A branch holds every step its
    /// heads had seen, so it is enough that this one holds the other's heads.
    pub(crate) fn has_all_of(&self, other: &Self, history: &History<Primitives>) -> bool {
        other
            .heads
            .iter()
            .all(|&head| history.number(head).is_some_and(|number| self.steps.contains(&number)))
    }

    /// Whether it holds the delivered step `number`.
    pub(crate) fn holds(&self, number: usize) -> bool {
        self.steps.contains(&number)
    }

    /// Whether it holds out the removals of the delivered step `number`: whether they crossed someone's work.
    pub(crate) fn holds_out(&self, number: usize) -> bool {
        self.held_out.contains(&number)
    }

    /// The numbers of the steps it holds that `author` made on `device`, in the order made.
    pub(crate) fn made_by(&self, author: AuthorId, device: DeviceId) -> impl Iterator<Item = usize> + '_ {
        self.made_by.get(&(author, device)).into_iter().flatten().copied()
    }

    /// The content of the branch: texts, id lists and registers, with its crossed removals held out.
    #[must_use]
    pub fn content(&self) -> &Content {
        &self.content
    }

    /// The last dot of each step of the branch that no other step of it names as a parent: the parents of the next
    /// step made on it.
    #[must_use]
    pub fn heads(&self) -> &BTreeSet<Dot> {
        &self.heads
    }

    /// The removals in the branch that crossed someone's work, each with the steps it crossed (D3036): the authors of
    /// both are to be told. Each removal is held out of the branch, and [`Branch::after`] it holds it. This is state,
    /// as a register's losers are (D3048): once crossed, always crossed.
    #[must_use]
    pub fn crossings(&self) -> &BTreeMap<Dot, BTreeSet<Dot>> {
        &self.crossings
    }

    /// Takes in step `number` with every step it had seen that is not here yet, in the order they were delivered: a
    /// merge brings in the branch it merges this way, unless it is refused.
    fn join(&mut self, number: usize, steps: &Steps<'_>) {
        let history = steps.history;
        let mut joining = BTreeSet::new();
        let mut walking = vec![number];
        while let Some(at) = walking.pop() {
            if !self.steps.contains(&at) && joining.insert(at) {
                walking.extend(history.seen_by(at));
            }
        }
        let mut replay = false;
        for at in joining {
            let step = &history.steps()[at];
            self.steps.insert(at);
            self.made_by
                .entry((step.author, step.id.device))
                .or_default()
                .insert(at);
            // A refused step brings nothing in and is no head: the next step made here does not follow it (D3042).
            if !history.is_refused(step.id) {
                for parent in &step.parents {
                    self.heads.remove(parent);
                }
                self.heads.insert(step.last());
            }
            replay |= self.cross(at, steps);
            if !replay && !history.is_refused(step.id) {
                self.content.apply(step, !self.held_out.contains(&at));
            }
        }
        if replay {
            self.replay(history);
        }
    }

    /// Finds what step `number`, joining, crosses or is crossed by among the steps here, and holds out the removals.
    /// Returns whether a removal applied before is now held out, so that the content must be made again.
    fn cross(&mut self, number: usize, steps: &Steps<'_>) -> bool {
        let history = steps.history;
        if history.is_refused(history.steps()[number].id) {
            return false;
        }
        let footprint = &steps.footprints[number];
        // An empty range (first after last) removes nothing.
        let used = footprint
            .removes
            .iter()
            .filter(|range| range.first <= range.last)
            .flat_map(|range| {
                steps
                    .users
                    .range(range.first_dot()..=range.last_dot())
                    .flat_map(|(_, users)| users)
            });
        for &user in used {
            // The step joining is not applied yet: holding it out needs no new content.
            if self.crossed(number, user, steps) {
                self.hold_out(number, user, history);
            }
        }
        let mut replay = false;
        for thing in footprint.uses() {
            let start = Dot {
                device: thing.device,
                counter: 0,
            };
            for &remover in steps.removers.range(start..=thing).flat_map(|(_, removers)| removers) {
                // A removal here before was applied.
                if self.crossed(remover, number, steps) {
                    replay |= self.hold_out(remover, number, history);
                }
            }
        }
        replay
    }

    /// Whether the removal `remover` crosses the work of `user`: both here and applied, made at once, and the one
    /// removes what the other uses.
    fn crossed(&self, remover: usize, user: usize, steps: &Steps<'_>) -> bool {
        let history = steps.history;
        let here = |number: usize| self.steps.contains(&number) && !history.is_refused(history.steps()[number].id);
        remover != user
            && here(remover)
            && here(user)
            && steps.footprints[remover].crosses(&steps.footprints[user])
            && !history.has_seen(remover, user)
            && !history.has_seen(user, remover)
    }

    /// Holds out the removal `remover`, which crossed `user`. Returns whether it was not held out before.
    fn hold_out(&mut self, remover: usize, user: usize, history: &History<Primitives>) -> bool {
        let id = |number: usize| history.steps()[number].id;
        self.crossings.entry(id(remover)).or_default().insert(id(user));
        self.held_out.insert(remover)
    }

    /// Makes the content again from the steps here, in the order delivered.
    fn replay(&mut self, history: &History<Primitives>) {
        self.content = Content::default();
        for &number in &self.steps {
            let step = &history.steps()[number];
            if !history.is_refused(step.id) {
                self.content.apply(step, !self.held_out.contains(&number));
            }
        }
    }
}

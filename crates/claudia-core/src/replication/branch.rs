//! A branch and what it holds (D3036): the steps its heads have seen, by their parents, and the content they make.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::footprint_index::FootprintIndex;
use super::locks::Locks;
use super::{
    AuthorId, Content, Dot, DotRange, HiddenStep, History, OpeningId, Payload, Pending, Primitive, Primitives, Step,
};

/// A branch of a document's history (glossary: branch), as a step is made on it or its content is read (D3036).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Branch {
    /// Main: the branch the document's creating step started (D3036, D3055), named by the creating step's id on
    /// every replica. `Branch::Id` of that id is main too.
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

    /// Whether `step`, delivered to `history`, joins this branch by itself, bringing what it had seen.
    fn takes(&self, step: &Step<Primitives>, history: &History<Primitives>) -> bool {
        match self {
            Self::Main | Self::Id(_) => history.branch_of_step(step) == *self,
            Self::From(heads) => heads.contains(&step.last()),
        }
    }

    /// The branch a step with the id `id`, made on this one, names: the step's own id for a branch it starts, and
    /// `main`, the creating step's id, for main (D3055).
    pub(crate) fn of_step_made(&self, id: Dot, main: Dot) -> Dot {
        match self {
            Self::Main => main,
            Self::Id(branch) => *branch,
            Self::From(_) => id,
        }
    }

    /// The same branch with main called [`Branch::Main`]: `Branch::Id` of the creating step `main` is main (D3055).
    pub(crate) fn resolved(&self, main: Option<Dot>) -> Self {
        match self {
            Self::Id(id) if Some(*id) == main => Self::Main,
            _ => self.clone(),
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
    /// The same, by the author and opening that made them: what their undo stacks are made of (D3031).
    made_by: BTreeMap<(AuthorId, OpeningId), BTreeSet<usize>>,
    heads: BTreeSet<Dot>,
    /// The numbers of its crossed removals, whose `DeleteIds` it does not apply.
    held_out: BTreeSet<usize>,
    crossings: BTreeMap<Dot, BTreeSet<Dot>>,
    /// The numbers of its pending steps (P2P design, decision 25): hidden ones are not applied and pass on nothing
    /// they had seen; released ones count as made after the release.
    pending: Judged,
    /// The claims each of its hidden steps is hidden behind, by number: every one, where `pending` names one.
    hiding: BTreeMap<usize, BTreeSet<Dot>>,
    /// Its steps held back until a release, by number, with every claim they wait for: those hidden behind a claim,
    /// and those with a held-back step among their parents, which wait with it (Taiga #1116). None is applied, none
    /// is a head, and none passes on what it had seen.
    held_back: BTreeMap<usize, (Dot, BTreeSet<Dot>)>,
    /// The steps of the author an author's view is made for that it shows though held back, by number (Taiga #1117).
    lifted: BTreeMap<usize, Lifted>,
    /// Everyone's held-back steps it shows because a lifted step was made on top of them, by number.
    shown_with: BTreeSet<usize>,
    /// The steps that a lifted step, or one shown with it, brought in, by the number of the step that brought them.
    brought: BTreeMap<usize, BTreeSet<usize>>,
    /// Whether a refused merge is among its steps: what was made on it may name what the merge did not bring in (D3197).
    lacks_merged: bool,
    content: Content,
}

/// The pending steps of a branch, by number, with their ids.
type Judged = BTreeMap<usize, (Dot, Pending)>;

/// What a branch view reads of the replica: the history, the footprint index of its steps, and the lock stream.
pub(crate) struct Steps<'a> {
    pub(crate) history: &'a History<Primitives>,
    pub(crate) index: &'a FootprintIndex,
    /// The lock stream, for pending steps.
    pub(crate) locks: &'a Locks,
}

impl BranchView {
    /// The view of `branch` built from every step delivered so far.
    pub(crate) fn build(branch: &Branch, steps: &Steps<'_>) -> Self {
        Self::default().built(branch, steps)
    }

    /// The view of `branch` as `author` sees it (Taiga #1117): their own steps hidden behind a claim are shown, as the
    /// branch shows them once the claim is released. Their text stands where the release puts it, since text keeps
    /// its own timestamp (D3063); their sets do not, since the release's timestamp is not known yet.
    /// What it lifts is read from `kept`, the branch as everyone has it: the author's held-back steps, each with the
    /// held-back steps it was made on (Taiga #1116).
    pub(crate) fn build_shown_to(branch: &Branch, steps: &Steps<'_>, author: AuthorId, kept: &Self) -> Self {
        let (lifted, shown_with) = kept.lifts_for(author, steps.history);
        Self {
            lifted,
            shown_with,
            ..Self::default()
        }
        .built(branch, steps)
    }

    /// This view with every step delivered so far taken in.
    fn built(mut self, branch: &Branch, steps: &Steps<'_>) -> Self {
        for (number, step) in steps.history.steps().iter().enumerate() {
            self.take(branch, number, step, steps);
        }
        self
    }

    /// Takes in the delivered step `number` if it joins `branch` by itself.
    pub(crate) fn take(&mut self, branch: &Branch, number: usize, step: &Step<Primitives>, steps: &Steps<'_>) {
        if branch.takes(step, steps.history) {
            self.join(branch, number, steps);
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

    /// The numbers of the steps it holds that `author` made in `opening`, in the order made.
    pub(crate) fn made_by(&self, author: AuthorId, opening: OpeningId) -> impl Iterator<Item = usize> + '_ {
        self.made_by.get(&(author, opening)).into_iter().flatten().copied()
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

    /// The steps of the branch that are pending (P2P design, decision 25), by id: hidden until their claim is released,
    /// or made after the release. Both their authors and the claimant are to be told.
    #[must_use]
    pub fn pending(&self) -> BTreeMap<Dot, Pending> {
        self.pending
            .keys()
            .chain(self.held_back.keys())
            .filter_map(|&number| self.judged(number))
            .collect()
    }

    /// How the step `number` here is pending, if it is. Held back, it is hidden: behind the claim the lock stream
    /// names when it touched one itself, else behind the smallest claim it waits for (Taiga #1116). Hidden wins over
    /// made after.
    fn judged(&self, number: usize) -> Option<(Dot, Pending)> {
        let own = self.pending.get(&number).copied();
        let Some((id, claims)) = self.held_back.get(&number) else {
            return own;
        };
        match own {
            Some((_, Pending::Hidden { .. })) => own,
            _ => Some((
                *id,
                Pending::Hidden {
                    claim: *claims.first()?,
                },
            )),
        }
    }

    /// Whether `steps` now judge the steps here pending otherwise than when they joined (P2P design, decision 25), or
    /// hide a hidden step behind other claims: a claim or a release came. Then the branch is to be made again; what
    /// waits with a held-back step follows from these judgements (Taiga #1116).
    pub(crate) fn is_judged_otherwise(&self, branch: &Branch, steps: &Steps<'_>) -> bool {
        let judged: Judged = self
            .steps
            .iter()
            .filter_map(|&number| {
                Some((
                    number,
                    (
                        steps.history.steps()[number].id,
                        steps.locks.pending(branch, number, steps.history, steps.index)?,
                    ),
                ))
            })
            .collect();
        let hiding_otherwise = || {
            self.hiding
                .iter()
                .any(|(&number, hiding)| steps.locks.hiding(branch, number, steps.history, steps.index) != *hiding)
        };
        judged != self.pending || hiding_otherwise()
    }

    /// The content and the author's hidden steps it shows, by id, taken out of a view made by
    /// [`BranchView::build_shown_to`]. Each shows its own dots, and those of the steps shown with it and brought in
    /// with them, save what `kept`, the branch as everyone has it, shows: that does not wait.
    pub(crate) fn into_shown(self, history: &History<Primitives>, kept: &Self) -> (Content, BTreeMap<Dot, HiddenStep>) {
        let hidden = self
            .lifted
            .iter()
            .map(|(&number, lifted)| {
                let with: BTreeSet<usize> = std::iter::once(number).chain(lifted.brings.iter().copied()).collect();
                let brought = with.iter().filter_map(|at| self.brought.get(at)).flatten().copied();
                let waits: BTreeSet<usize> = with
                    .iter()
                    .copied()
                    .chain(brought)
                    .filter(|&at| at == number || (self.shows(at) && !kept.shows(at)))
                    .collect();
                let hidden = HiddenStep {
                    claims: lifted.claims.clone(),
                    shown: waits
                        .into_iter()
                        .flat_map(|at| dots_shown(&history.steps()[at]))
                        .collect(),
                };
                (history.steps()[number].id, hidden)
            })
            .collect();
        (self.content, hidden)
    }

    /// Whether `author` has a step here held back until a release that their view shows: none of the claims it waits
    /// for is this replica's (Taiga #1117).
    pub(crate) fn shows_hidden_of(&self, author: AuthorId, history: &History<Primitives>) -> bool {
        self.held_back
            .iter()
            .any(|(&number, (_, claims))| shown_to_author(author, number, claims, history))
    }

    /// Whether the step `number` here is hidden, pending a claim not released, and not shown to this view's author.
    fn is_hidden(&self, number: usize) -> bool {
        self.held_back.contains_key(&number) && !self.lifted.contains_key(&number) && !self.shown_with.contains(&number)
    }

    /// Whether it holds the step `number` of [`History::steps`] and shows it: a step hidden behind a claim is not shown
    /// until its release (P2P design, decision 25). A refused step it holds counts as shown, though it changes nothing.
    #[must_use]
    pub fn shows(&self, number: usize) -> bool {
        self.holds(number) && !self.is_hidden(number)
    }

    /// The claim the step `number` here is hidden behind, if it is, whoever this view is shown to: for an undo, read
    /// on kept views only.
    pub(crate) fn hidden_behind(&self, number: usize) -> Option<Dot> {
        match self.judged(number) {
            Some((_, Pending::Hidden { claim })) => Some(claim),
            _ => None,
        }
    }

    /// The Lamport timestamp the sets of step `number` stand at: one past its claim's release when it was pending.
    fn lamport_of(&self, number: usize, step: &Step<Primitives>) -> u64 {
        match self.pending.get(&number) {
            Some(&(_, Pending::After { lamport, .. })) => lamport,
            _ => step.lamport,
        }
    }

    /// Takes in step `number` with every step it had seen that is not here yet, in the order they were delivered: a
    /// merge brings in the branch it merges this way, unless it is refused or held back, which joins alone.
    fn join(&mut self, branch: &Branch, number: usize, steps: &Steps<'_>) {
        let history = steps.history;
        let (mut joining, waits_for) = self.not_here_before(number, history);
        self.judge(branch, number, steps, waits_for);
        if self.is_hidden(number) {
            joining = BTreeSet::from([number]);
        }
        let mut replay = self.is_joined_late(&joining);
        for at in joining {
            let step = &history.steps()[at];
            self.mark_brought(number, at);
            self.steps.insert(at);
            self.made_by
                .entry((step.author, step.id.opening))
                .or_default()
                .insert(at);
            // A refused or held-back step is no head: the next step made here does not follow it (D3042), and a removal
            // made here does not count as having seen it.
            let shown = !history.is_refused(step.id) && !self.is_hidden(at);
            if shown {
                for parent in &step.parents {
                    self.heads.remove(parent);
                }
                self.heads.insert(step.last());
            }
            self.lacks_merged |= history.is_refused_merge(at);
            replay |= self.cross(at, steps);
            if !replay {
                self.apply(at, history);
            }
        }
        if replay {
            self.replay(history);
        }
    }

    /// Whether steps here may name what only `joining` brings in: they were made on a merge that is refused, and so left it out.
    /// Applied in the order delivered, it comes before them.
    fn is_joined_late(&self, joining: &BTreeSet<usize>) -> bool {
        self.lacks_merged && joining.first() < self.steps.last()
    }

    /// The steps not here yet that the delivered step `number` had seen, itself included, and every claim that the
    /// held-back steps here among their parents wait for.
    fn not_here_before(&self, number: usize, history: &History<Primitives>) -> (BTreeSet<usize>, BTreeSet<Dot>) {
        let mut joining = BTreeSet::new();
        let mut waits_for = BTreeSet::new();
        let mut walking = vec![number];
        while let Some(at) = walking.pop() {
            if let Some((_, claims)) = self.held_back.get(&at) {
                waits_for.extend(claims);
            } else if !self.steps.contains(&at) && joining.insert(at) {
                walking.extend(history.seen_by(at));
            }
        }
        (joining, waits_for)
    }

    /// Judges the delivered step `number` pending or not. It is held back when it is hidden behind a claim, or when a
    /// step it had seen is held back: then it waits for `waits_for` too (Taiga #1116). The steps a merge brings in
    /// were made on other branches, which this branch's claims do not cover.
    fn judge(&mut self, branch: &Branch, number: usize, steps: &Steps<'_>, mut waits_for: BTreeSet<Dot>) {
        let pending = steps.locks.pending(branch, number, steps.history, steps.index);
        let id = steps.history.steps()[number].id;
        if let Some(pending) = pending {
            self.pending.insert(number, (id, pending));
        }
        if let Some(Pending::Hidden { .. }) = pending {
            let hiding = steps.locks.hiding(branch, number, steps.history, steps.index);
            waits_for.extend(&hiding);
            self.hiding.insert(number, hiding);
        }
        if !waits_for.is_empty() {
            self.held_back.insert(number, (id, waits_for));
        }
    }

    /// Records that the step `at` joins with `joined`, if `joined` is lifted or shown with a lifted step: it brings
    /// `at` in, and `at` waits with it (Taiga #1117).
    fn mark_brought(&mut self, joined: usize, at: usize) {
        if at != joined && (self.lifted.contains_key(&joined) || self.shown_with.contains(&joined)) {
            self.brought.entry(joined).or_default().insert(at);
        }
    }

    /// Finds what step `number`, joining, crosses or is crossed by among the steps here, and holds out the removals.
    /// Returns whether a removal applied before is now held out, so that the content must be made again.
    fn cross(&mut self, number: usize, steps: &Steps<'_>) -> bool {
        let history = steps.history;
        if history.is_refused(history.steps()[number].id) {
            return false;
        }
        let footprint = steps.index.footprint(number);
        for user in steps.index.using_removed(footprint) {
            // The step joining is not applied yet: holding it out needs no new content.
            if self.crossed(number, user, steps) {
                self.hold_out(number, user, history);
            }
        }
        let mut replay = false;
        for remover in steps.index.removing_used(footprint) {
            // A removal here before was applied.
            if self.crossed(remover, number, steps) {
                replay |= self.hold_out(remover, number, history);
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
            && steps.index.footprint(remover).crosses(steps.index.footprint(user))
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
        for number in self.steps.clone() {
            self.apply(number, history);
        }
    }

    /// Applies step `number`, which is here, to the content: nothing of a hidden one, and of a refused one only the places
    /// of what it inserted (D3197).
    fn apply(&mut self, number: usize, history: &History<Primitives>) {
        let step = &history.steps()[number];
        if history.is_refused(step.id) {
            self.content.apply_refused(step);
        } else if !self.is_hidden(number) {
            let lamport = self.lamport_of(number, step);
            self.content.apply(step, !self.held_out.contains(&number), lamport);
        }
    }
}

/// A step of the author a view shows though held back (Taiga #1117): the claims it waits for, and the held-back steps
/// it was made on, which it shows with it (Taiga #1116).
#[derive(Debug, Clone, Default)]
struct Lifted {
    claims: BTreeSet<Dot>,
    brings: BTreeSet<usize>,
}

/// Whether `author`'s view shows the delivered step `number`, hidden behind `claims`: it is theirs, and no claim of
/// this replica hides it (D3075: by author, not claimant).
fn shown_to_author(author: AuthorId, number: usize, claims: &BTreeSet<Dot>, history: &History<Primitives>) -> bool {
    history.steps()[number].author == author
        && !claims.is_empty()
        && claims.iter().all(|claim| claim.opening != history.opening())
}

/// The dots `step` makes visible: its own, which it inserts, and those it revives (Taiga #1117).
fn dots_shown(step: &Step<Primitives>) -> Vec<DotRange> {
    let own = DotRange {
        opening: step.id.opening,
        first: step.id.counter,
        last: step.last().counter,
    };
    let revived = step.payload.0.iter().flat_map(|primitive| match primitive {
        Primitive::Revive { ranges, .. } | Primitive::ReviveIds { ranges, .. } => ranges.as_slice(),
        _ => &[],
    });
    std::iter::once(own).chain(revived.copied()).collect()
}

mod lifting;

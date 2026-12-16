//! The branches a replica keeps up to date, and the footprints of its steps (D3030, D3036).

use std::collections::{BTreeMap, BTreeSet};

use super::branch::Steps;
use super::locks::Locks;
use super::{Branch, BranchView, Dot, DotRange, Footprint, History, Key, LockEntry, Primitives};

/// The views of the branches in use on a replica: main always, others from when they are first read or made on, each
/// kept up to date as steps are delivered. With them, the footprint of every step delivered and an index of the
/// things the steps use and remove, so that a crossing is found without a walk through the history.
#[derive(Debug, Clone)]
pub(crate) struct Branches {
    views: BTreeMap<Branch, BranchView>,
    footprints: Vec<Footprint>,
    users: BTreeMap<Dot, Vec<usize>>,
    removers: BTreeMap<Dot, Vec<usize>>,
    /// The steps that set each register.
    setters: BTreeMap<Key, Vec<usize>>,
    /// The steps each merge brings in (P2P design, decision 21).
    brought: BTreeMap<usize, Vec<usize>>,
}

impl Default for Branches {
    fn default() -> Self {
        Self {
            views: BTreeMap::from([(Branch::Main, BranchView::default())]),
            footprints: Vec::new(),
            users: BTreeMap::new(),
            removers: BTreeMap::new(),
            setters: BTreeMap::new(),
            brought: BTreeMap::new(),
        }
    }
}

impl Branches {
    /// Takes in the steps of `history` delivered from number `first` on.
    pub(crate) fn take_in(&mut self, history: &History<Primitives>, locks: &Locks, first: usize) {
        for (number, step) in history.steps().iter().enumerate().skip(first) {
            let brought = history.brought_in(number);
            if !brought.is_empty() {
                self.brought.insert(number, brought);
            }
            let footprint = Footprint::of(&step.payload);
            for thing in footprint.uses() {
                self.users.entry(thing).or_default().push(number);
            }
            for range in &footprint.removes {
                self.removers.entry(range.first_dot()).or_default().push(number);
            }
            for register in &footprint.sets {
                self.setters.entry(register.clone()).or_default().push(number);
            }
            self.footprints.push(footprint);
            let steps = steps(
                &self.footprints,
                &self.users,
                &self.removers,
                &self.brought,
                history,
                locks,
            );
            for (branch, view) in &mut self.views {
                view.take(branch, number, step, &steps);
            }
        }
    }

    /// Takes in that lock entries were delivered or pruned: makes again each branch in use whose pending steps they
    /// change (P2P design, decision 25). Linear in the branch, and only when a claim or a release changes what is
    /// pending.
    pub(crate) fn take_locks(&mut self, history: &History<Primitives>, locks: &Locks) {
        let steps = steps(
            &self.footprints,
            &self.users,
            &self.removers,
            &self.brought,
            history,
            locks,
        );
        for (branch, view) in &mut self.views {
            if view.is_judged_otherwise(branch, &steps) {
                *view = BranchView::build(branch, &steps);
            }
        }
    }

    /// The view of `branch`, built from the history when it is first asked for.
    pub(crate) fn view(&mut self, branch: &Branch, history: &History<Primitives>, locks: &Locks) -> &BranchView {
        if !self.views.contains_key(branch) {
            let steps = steps(
                &self.footprints,
                &self.users,
                &self.removers,
                &self.brought,
                history,
                locks,
            );
            let view = BranchView::build(branch, &steps);
            self.views.insert(branch.clone(), view);
        }
        &self.views[branch]
    }

    /// Whether `primitives` made on `branch` now, or the steps they would bring in from `merged`, touch an id of
    /// `held` (D3030). What a merge brings in is counted from the parents it will have, as every replica counts it
    /// when the merge arrives.
    #[expect(
        clippy::too_many_arguments,
        reason = "where, merging what, the footprint, the ids held, and what the branches are read from"
    )]
    pub(crate) fn touches(
        &mut self,
        branch: &Branch,
        merged: &[Branch],
        footprint: &Footprint,
        held: &[DotRange],
        history: &History<Primitives>,
        locks: &Locks,
    ) -> bool {
        if footprint.meets(held) {
            return true;
        }
        if merged.is_empty() {
            return false;
        }
        let parents = self.parents_of(branch, merged, history, locks);
        let own = branch.of_step_made(history.next_id());
        history
            .brought_in_by(parents.iter().filter_map(|&parent| history.number(parent)), own)
            .into_iter()
            .any(|number| self.footprints[number].meets(held))
    }

    /// The parents of the next step made on `branch`, merging `merged`: the heads of each.
    pub(crate) fn parents_of(
        &mut self,
        branch: &Branch,
        merged: &[Branch],
        history: &History<Primitives>,
        locks: &Locks,
    ) -> BTreeSet<Dot> {
        let mut parents = BTreeSet::new();
        for heads_of in std::iter::once(branch).chain(merged) {
            parents.extend(self.view(heads_of, history, locks).heads());
        }
        parents
    }

    /// Whether `others` holds a step `branch` has not (D3027).
    pub(crate) fn went_on(
        &mut self,
        branch: &Branch,
        others: &Branch,
        history: &History<Primitives>,
        locks: &Locks,
    ) -> bool {
        self.view(branch, history, locks);
        self.view(others, history, locks);
        !self.views[branch].has_all_of(&self.views[others], history)
    }

    /// The steps of `branch` that an undo of step `undone` with the footprint `undo` would meet (D3031): applied steps
    /// that `undone` had not seen and whose footprint the undo's meets, save the undone step's author's later steps
    /// on the same device that had seen it, which its stacks order. Found by the things and registers they touch,
    /// not by a walk through the history. A removal held out of the branch removes nothing there.
    pub(crate) fn meeting(
        &mut self,
        branch: &Branch,
        undone: usize,
        undo: &Footprint,
        history: &History<Primitives>,
        locks: &Locks,
    ) -> BTreeSet<Dot> {
        self.view(branch, history, locks);
        let view = &self.views[branch];
        let reversed = &history.steps()[undone];
        let removed = undo
            .removes
            .iter()
            .filter(|range| range.first <= range.last)
            .flat_map(|range| {
                let (first, last) = (range.first_dot(), range.last_dot());
                self.users.range(first..=last).flat_map(|(_, users)| users)
            });
        let removing = undo.uses().flat_map(|thing| {
            let start = Dot {
                device: thing.device,
                counter: 0,
            };
            self.removers.range(start..=thing).flat_map(|(_, removers)| removers)
        });
        let setting = undo.sets.iter().filter_map(|key| self.setters.get(key)).flatten();
        let candidates: BTreeSet<usize> = removed.chain(removing).chain(setting).copied().collect();
        candidates
            .into_iter()
            .filter(|&number| {
                let step = &history.steps()[number];
                let mut theirs = self.footprints[number].clone();
                if view.holds_out(number) {
                    theirs.removes.clear();
                }
                let own = step.author == reversed.author && step.id.device == reversed.id.device;
                number != undone
                    && view.holds(number)
                    && !history.is_refused(step.id)
                    && !history.has_seen(undone, number)
                    && !(own && history.has_seen(number, undone))
                    && undo.overlap(&theirs).is_some()
            })
            .map(|number| history.steps()[number].id)
            .collect()
    }

    /// Whether `claim`, on `branch`, made some step pending (D3032): then it is kept for good.
    pub(crate) fn made_pending(
        &self,
        branch: &Branch,
        claim: &LockEntry,
        history: &History<Primitives>,
        locks: &Locks,
    ) -> bool {
        let steps = self.steps(history, locks);
        (0..history.steps().len()).any(|number| steps.behind(branch, claim, number).is_some())
    }

    /// What a branch view reads.
    fn steps<'a>(&'a self, history: &'a History<Primitives>, locks: &'a Locks) -> Steps<'a> {
        steps(
            &self.footprints,
            &self.users,
            &self.removers,
            &self.brought,
            history,
            locks,
        )
    }

    /// The view of main.
    pub(crate) fn main(&self) -> &BranchView {
        &self.views[&Branch::Main]
    }
}

/// What a branch view reads, from the fields of [`Branches`] it needs, so that the views can be borrowed apart.
fn steps<'a>(
    footprints: &'a [Footprint],
    users: &'a BTreeMap<Dot, Vec<usize>>,
    removers: &'a BTreeMap<Dot, Vec<usize>>,
    brought: &'a BTreeMap<usize, Vec<usize>>,
    history: &'a History<Primitives>,
    locks: &'a Locks,
) -> Steps<'a> {
    Steps {
        history,
        footprints,
        users,
        removers,
        locks,
        brought,
    }
}

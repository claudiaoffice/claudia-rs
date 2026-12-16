//! The branches a replica keeps up to date, and the footprints of its steps (D3030, D3036).

use std::collections::{BTreeMap, BTreeSet};

use super::branch::Steps;
use super::{Branch, BranchView, Dot, Footprint, History, Key, Primitives};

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
}

impl Default for Branches {
    fn default() -> Self {
        Self {
            views: BTreeMap::from([(Branch::Main, BranchView::default())]),
            footprints: Vec::new(),
            users: BTreeMap::new(),
            removers: BTreeMap::new(),
            setters: BTreeMap::new(),
        }
    }
}

impl Branches {
    /// Takes in the steps of `history` delivered from number `first` on.
    pub(crate) fn take_in(&mut self, history: &History<Primitives>, first: usize) {
        for (number, step) in history.steps().iter().enumerate().skip(first) {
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
            let steps = Steps {
                history,
                footprints: &self.footprints,
                users: &self.users,
                removers: &self.removers,
            };
            for (branch, view) in &mut self.views {
                view.take(branch, number, step, &steps);
            }
        }
    }

    /// The view of `branch`, built from the history when it is first asked for.
    pub(crate) fn view(&mut self, branch: &Branch, history: &History<Primitives>) -> &BranchView {
        if !self.views.contains_key(branch) {
            let steps = Steps {
                history,
                footprints: &self.footprints,
                users: &self.users,
                removers: &self.removers,
            };
            let view = BranchView::build(branch, &steps);
            self.views.insert(branch.clone(), view);
        }
        &self.views[branch]
    }

    /// Whether `others` holds a step `branch` has not (D3027).
    pub(crate) fn went_on(&mut self, branch: &Branch, others: &Branch, history: &History<Primitives>) -> bool {
        self.view(branch, history);
        self.view(others, history);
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
    ) -> BTreeSet<Dot> {
        self.view(branch, history);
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

    /// The view of main.
    pub(crate) fn main(&self) -> &BranchView {
        &self.views[&Branch::Main]
    }
}

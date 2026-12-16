//! The branches a replica keeps up to date, and the footprints of its steps (D3030, D3036).

use std::collections::BTreeMap;

use super::branch::Steps;
use super::{Branch, BranchView, Dot, Footprint, History, Primitives};

/// The views of the branches in use on a replica: main always, others from when they are first read or made on, each
/// kept up to date as steps are delivered. With them, the footprint of every step delivered and an index of the
/// things the steps use and remove, so that a crossing is found without a walk through the history.
#[derive(Debug, Clone)]
pub(crate) struct Branches {
    views: BTreeMap<Branch, BranchView>,
    footprints: Vec<Footprint>,
    users: BTreeMap<Dot, Vec<usize>>,
    removers: BTreeMap<Dot, Vec<usize>>,
}

impl Default for Branches {
    fn default() -> Self {
        Self {
            views: BTreeMap::from([(Branch::Main, BranchView::default())]),
            footprints: Vec::new(),
            users: BTreeMap::new(),
            removers: BTreeMap::new(),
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
                let first = Dot {
                    device: range.device,
                    counter: range.first,
                };
                self.removers.entry(first).or_default().push(number);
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

    /// The view of main.
    pub(crate) fn main(&self) -> &BranchView {
        &self.views[&Branch::Main]
    }
}

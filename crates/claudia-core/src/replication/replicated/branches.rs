//! The branch views a replica keeps up to date (D3036), with the footprint index of its steps (D3030): the part of
//! [`Replicated`](super::Replicated) that its steps and lock entries are taken into.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::replication::branch::Steps;
use crate::replication::footprint_index::FootprintIndex;
use crate::replication::locks::Locks;
use crate::replication::{AuthorBranchView, AuthorId, Branch, BranchView, Dot, Footprint, History, Primitives};

/// An undo or a redo as it is checked (D3059): the step it reverses, what the undo touches, and the units of the same
/// stack above it that were passed over and so are still done.
pub(super) struct Undoing<'a> {
    /// The number of the step it reverses.
    pub(super) step: usize,
    /// The footprint of the undo.
    pub(super) footprint: &'a Footprint,
    /// The units above it passed over.
    pub(super) still_done: &'a BTreeSet<Dot>,
}

/// The views of the branches in use on a replica: main always, others from when they are first read or made on, each
/// kept up to date as steps are delivered. With them, the footprint index of the steps delivered, so that a crossing
/// is found without a walk through the history.
#[derive(Debug, Clone)]
pub(super) struct Branches {
    views: BTreeMap<Branch, BranchView>,
    index: FootprintIndex,
}

impl Default for Branches {
    fn default() -> Self {
        Self {
            views: BTreeMap::from([(Branch::Main, BranchView::default())]),
            index: FootprintIndex::default(),
        }
    }
}

impl Branches {
    /// Takes in the steps of `history` delivered from number `first` on. The index takes them all in first: a view
    /// taking in a step finds others in the index only among the steps it holds.
    pub(super) fn take_in(&mut self, history: &History<Primitives>, locks: &Locks, first: usize) {
        self.index.take_in(history, first);
        let steps = Steps {
            history,
            index: &self.index,
            locks,
        };
        for (number, step) in history.steps().iter().enumerate().skip(first) {
            for (branch, view) in &mut self.views {
                view.take(branch, number, step, &steps);
            }
        }
    }

    /// Takes in that lock entries were delivered or pruned: makes again each branch in use whose pending steps they
    /// change (P2P design, decision 25). Linear in the branch, and only when a claim or a release changes what is
    /// pending.
    pub(super) fn take_locks(&mut self, history: &History<Primitives>, locks: &Locks) {
        let steps = Steps {
            history,
            index: &self.index,
            locks,
        };
        for (branch, view) in &mut self.views {
            if view.is_judged_otherwise(branch, &steps) {
                *view = BranchView::build(branch, &steps);
            }
        }
    }

    /// Makes every branch in use again, as other steps or lock entries are refused now (D3197).
    pub(super) fn judge_again(&mut self, history: &History<Primitives>, locks: &Locks) {
        self.index.judge_again(history);
        let steps = Steps {
            history,
            index: &self.index,
            locks,
        };
        for (branch, view) in &mut self.views {
            *view = BranchView::build(branch, &steps);
        }
    }

    /// The view of `branch`, built from the history when it is first asked for.
    pub(super) fn view(&mut self, branch: &Branch, history: &History<Primitives>, locks: &Locks) -> &BranchView {
        if !self.views.contains_key(branch) {
            let steps = Steps {
                history,
                index: &self.index,
                locks,
            };
            let view = BranchView::build(branch, &steps);
            self.views.insert(branch.clone(), view);
        }
        &self.views[branch]
    }

    /// `branch` as `author` sees it (Taiga #1117): made from the history for this once, their hidden steps shown, when
    /// they have any there; otherwise the view kept of `branch`.
    pub(super) fn author_view(
        &mut self,
        branch: &Branch,
        author: AuthorId,
        history: &History<Primitives>,
        locks: &Locks,
    ) -> AuthorBranchView<'_> {
        self.view(branch, history, locks);
        let steps = Steps {
            history,
            index: &self.index,
            locks,
        };
        let kept = &self.views[branch];
        // D3075: made for this once, and only while the author has a hidden step here.
        if !kept.shows_hidden_of(author, history) {
            return AuthorBranchView::new(Cow::Borrowed(kept.content()), BTreeMap::new());
        }
        let (shown, hidden) = BranchView::build_shown_to(branch, &steps, author, kept).into_shown(history, kept);
        AuthorBranchView::new(Cow::Owned(shown), hidden)
    }

    /// The steps a step made on `branch` now, merging `merged`, would bring in (P2P design, decision 21), counted from
    /// the parents it will have as every replica counts them when it arrives; none when it merges nothing or the
    /// document has no creating step yet.
    pub(super) fn bringing_in(
        &mut self,
        branch: &Branch,
        merged: &[Branch],
        history: &History<Primitives>,
        locks: &Locks,
    ) -> Vec<usize> {
        let Some(main) = history.creating_step().filter(|_| !merged.is_empty()) else {
            return Vec::new();
        };
        let parents = self.parents_of(branch, merged, history, locks);
        let own = branch.of_step_made(history.next_id(), main);
        history.brought_in_by(parents.iter().filter_map(|&parent| history.number(parent)), own)
    }

    /// The parents of the next step made on `branch`, merging `merged`: the heads of each.
    pub(super) fn parents_of(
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
    pub(super) fn went_on(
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

    /// The steps of `branch` that the undo `undoing` would meet (D3031, D3059): applied steps that the undone step had
    /// not seen and whose footprint the undo's meets, save the undone step's author's later steps in the same opening
    /// that had seen it, which its stacks order, unless they are still done above it (passed over). Found by the
    /// things and registers they touch, not by a walk through the history. A removal held out of the branch removes
    /// nothing there.
    pub(super) fn meeting(
        &mut self,
        branch: &Branch,
        undoing: &Undoing<'_>,
        history: &History<Primitives>,
        locks: &Locks,
    ) -> BTreeSet<Dot> {
        self.view(branch, history, locks);
        let view = &self.views[branch];
        let undone = undoing.step;
        let undo = undoing.footprint;
        let reversed = &history.steps()[undone];
        let index = &self.index;
        let candidates: BTreeSet<usize> = index
            .using_removed(undo)
            .chain(index.removing_used(undo))
            .chain(index.setting(undo))
            .collect();
        candidates
            .into_iter()
            .filter(|&number| {
                let step = &history.steps()[number];
                let mut theirs = index.footprint(number).clone();
                if view.holds_out(number) {
                    theirs.removes.clear();
                }
                let own = step.author == reversed.author && step.id.opening == reversed.id.opening;
                // D3071: a unit passed over is still done, so the undo beneath it must not overwrite it.
                let exempt = own && history.has_seen(number, undone) && !undoing.still_done.contains(&step.id);
                number != undone
                    && view.holds(number)
                    && !history.is_refused(step.id)
                    && !history.has_seen(undone, number)
                    && !exempt
                    && undo.overlap(&theirs).is_some()
            })
            .map(|number| history.steps()[number].id)
            .collect()
    }

    /// The footprint index of the steps delivered.
    pub(super) fn index(&self) -> &FootprintIndex {
        &self.index
    }

    /// The view of main.
    pub(super) fn main(&self) -> &BranchView {
        &self.views[&Branch::Main]
    }
}

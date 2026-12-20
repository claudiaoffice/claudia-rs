//! Steps made on top of a hidden step (Taiga #1116, D3063): they name what it made, so they wait with it.

use std::collections::{BTreeMap, BTreeSet};

use super::{BranchView, Lifted, Steps, dots_made, shown_to_author};
use crate::replication::{Branch, Dot, DotRange, History, Pending, Primitives};

/// A step made on top of hidden steps of its branch (Taiga #1116): hidden with them, behind their claims.
#[derive(Debug, Clone)]
pub(super) struct BuiltOnHidden {
    id: Dot,
    /// Every claim hiding a hidden step it was made on.
    claims: BTreeSet<Dot>,
    /// The numbers of the hidden steps in its past, which it shows with it when lifted.
    hidden: BTreeSet<usize>,
}

impl BuiltOnHidden {
    /// How it is pending: hidden behind the smallest of its claims, the same on every replica.
    pub(super) fn pending(&self) -> Option<(Dot, Pending)> {
        let &claim = self.claims.first()?;
        Some((self.id, Pending::Hidden { claim }))
    }

    /// Every claim hiding a hidden step it was made on.
    pub(super) fn claims(&self) -> &BTreeSet<Dot> {
        &self.claims
    }
}

impl BranchView {
    /// Judges whether the delivered step `number`, which touches no held part, was made on top of a hidden step: it
    /// names an id that a hidden step in its past made (Taiga #1116). Then it is hidden with that step, and lifted
    /// with it if it is this view's author's. Returns whether hidden steps already passed over are now shown.
    pub(super) fn judge_built_on(&mut self, branch: &Branch, number: usize, steps: &Steps<'_>) -> bool {
        let Some(built_on) = self.built_on_hidden(branch, number, steps) else {
            return false;
        };
        let lifts = self
            .shown_to
            .is_some_and(|author| shown_to_author(author, number, &built_on.claims, steps.history));
        let mut replay = false;
        if lifts {
            for &hidden in &built_on.hidden {
                replay |= self.steps.contains(&hidden) && self.shown_with.insert(hidden);
            }
            self.lifted.insert(
                number,
                Lifted {
                    claims: built_on.claims.clone(),
                    brings: built_on.hidden.clone(),
                },
            );
        }
        self.waiting_with.insert(number, built_on);
        replay
    }

    /// The hidden steps in the past of the delivered step `number` that made an id it names, with their claims, if
    /// there are any. A hidden step passes on nothing it had seen, so what a hidden merge brings in counts as its own.
    fn built_on_hidden(&self, branch: &Branch, number: usize, steps: &Steps<'_>) -> Option<BuiltOnHidden> {
        let history = steps.history;
        let mut built_on = BuiltOnHidden {
            id: history.steps()[number].id,
            claims: BTreeSet::new(),
            hidden: BTreeSet::new(),
        };
        for (hidden, with) in self.hidden_before(number, history) {
            let made: Vec<DotRange> = with.iter().map(|&at| dots_made(&history.steps()[at])).collect();
            if !steps.index.touches(number, &made) {
                continue;
            }
            built_on.hidden.extend(with);
            match self.waiting_with.get(&hidden) {
                Some(waiting) => {
                    built_on.hidden.extend(&waiting.hidden);
                    built_on.claims.extend(&waiting.claims);
                }
                None => built_on
                    .claims
                    .extend(steps.locks.hiding(branch, hidden, history, steps.index)),
            }
        }
        (!built_on.claims.is_empty()).then_some(built_on)
    }

    /// The hidden steps here in the past of the delivered step `number`, each with itself and the steps it alone
    /// brings in. A step that is not here is joining with `number`, as a merge brings it in, or lies behind a hidden
    /// step; the walk goes on through it.
    fn hidden_before(&self, number: usize, history: &History<Primitives>) -> BTreeMap<usize, BTreeSet<usize>> {
        let mut hidden: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        let mut walked = BTreeSet::new();
        let mut walking: Vec<(usize, Option<usize>)> = history.seen_by(number).map(|at| (at, None)).collect();
        while let Some((at, behind)) = walking.pop() {
            if !walked.insert((at, behind)) {
                continue;
            }
            let here = self.steps.contains(&at);
            let behind = match behind {
                Some(_) if here => continue,
                Some(step) => step,
                None if !here => {
                    walking.extend(history.seen_by(at).map(|seen| (seen, None)));
                    continue;
                }
                None if self.hidden_behind(at).is_some() => at,
                None => continue,
            };
            hidden.entry(behind).or_default().insert(at);
            walking.extend(history.seen_by(at).map(|seen| (seen, Some(behind))));
        }
        hidden
    }
}

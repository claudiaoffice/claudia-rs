//! Pending steps (P2P design, decision 25): which steps of a branch touched a part someone held, decided by every
//! replica alike from the steps and the lock stream.

use std::collections::BTreeSet;

use super::Locks;
use crate::replication::footprint_index::FootprintIndex;
use crate::replication::{Branch, Dot, History, LockEntry, Primitives, Step};

/// What a lock does to a step that touched the part it held, made by someone else without the claim in the step's
/// past (P2P design, decision 25).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pending {
    /// The claim is not released: the step is hidden on every replica, and passes on nothing it had seen.
    Hidden {
        /// The claim it waits for.
        claim: Dot,
    },
    /// The claim is released: the step counts as made after the release. Its sets stand at `lamport`, one past the
    /// release's Lamport timestamp; its text merges by ids as any text does.
    After {
        /// The claim it waited for.
        claim: Dot,
        /// The Lamport timestamp its sets count at.
        lamport: u64,
    },
}

impl Locks {
    /// Whether the delivered step `number` of `history`, made on `branch`, is pending, and how. It is when a claim
    /// covering the branch, which did not lose (decision 24), holds an id the step touches (D3030), the claim is not
    /// of the step's own claimant and had not seen the step, and the claim is not released or the step is not stamped
    /// after its release. A step that had seen the release is stamped after it, so it is never pending once the
    /// release is here. A merge touches what it brings in too (decision 21), and only the merge is pending: the steps
    /// it brings in join with it.
    pub(crate) fn pending(
        &self,
        branch: &Branch,
        number: usize,
        history: &History<Primitives>,
        index: &FootprintIndex,
    ) -> Option<Pending> {
        // Hidden behind any claim, else made after the latest release.
        let rank = |pending: &Pending| match *pending {
            Pending::Hidden { .. } => u64::MAX,
            Pending::After { lamport, .. } => lamport,
        };
        self.every_claim_on(branch)
            .filter_map(|claim| self.behind(branch, claim, number, history, index))
            .max_by_key(rank)
    }

    /// Every claim the delivered step `number`, made on `branch`, is hidden behind: covering the branch, not beaten and
    /// not released (Taiga #1117).
    pub(crate) fn hiding(
        &self,
        branch: &Branch,
        number: usize,
        history: &History<Primitives>,
        index: &FootprintIndex,
    ) -> BTreeSet<Dot> {
        self.every_claim_on(branch)
            .filter_map(|claim| match self.behind(branch, claim, number, history, index)? {
                Pending::Hidden { claim } => Some(claim),
                Pending::After { .. } => None,
            })
            .collect()
    }

    /// Whether the delivered step `number`, made on `branch`, is pending behind `claim`, a claim covering it, and how.
    pub(super) fn behind(
        &self,
        branch: &Branch,
        claim: &LockEntry,
        number: usize,
        history: &History<Primitives>,
        index: &FootprintIndex,
    ) -> Option<Pending> {
        let step = &history.steps()[number];
        if !made_on(branch, step, history)
            || history.is_refused(step.id)
            || claim.claimant() == (step.author, step.id.opening)
            || !index.touches(number, claim.holds())
            || claim_had_seen(claim, number, history)
            || self.is_beaten(claim, branch)
        {
            return None;
        }
        match self.release_of(claim.id) {
            None => Some(Pending::Hidden { claim: claim.id }),
            Some(release) if step.lamport <= release.lamport => Some(Pending::After {
                claim: claim.id,
                lamport: release.lamport.saturating_add(1),
            }),
            Some(_) => None,
        }
    }
}

/// Whether `claim` had seen step `number`, by its parents.
fn claim_had_seen(claim: &LockEntry, number: usize, history: &History<Primitives>) -> bool {
    claim
        .parents
        .iter()
        .filter_map(|&parent| history.number(parent))
        .any(|parent| history.has_seen(parent, number))
}

/// Whether `step` was made on `branch` itself, rather than brought into it. A claim covers main or a branch that
/// started; a branch not started yet has no claims.
fn made_on(branch: &Branch, step: &Step<Primitives>, history: &History<Primitives>) -> bool {
    !matches!(branch, Branch::From(_)) && history.branch_of_step(step) == *branch
}

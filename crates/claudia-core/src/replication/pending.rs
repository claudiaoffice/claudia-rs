//! Pending steps (P2P design, decision 25): which steps of a branch touched a part someone held, decided by every
//! replica alike from the steps and the lock stream.

use super::branch::Steps;
use super::{Branch, Dot, DotRange, LockEntry, Primitives, Step};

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

impl Steps<'_> {
    /// Whether the delivered step `number`, made on `branch`, is pending, and how. It is when a claim covering the
    /// branch, which did not lose (decision 24), holds an id the step touches (D3030), the claim is not of the step's
    /// own holder and had not seen the step, and the claim is not released or the step is not stamped after its
    /// release. A step that had seen the release is stamped after it, so it is never pending once the release is
    /// here. A merge touches what it brings in too (decision 21), and only the merge is pending: the steps it brings
    /// in join with it.
    pub(crate) fn judge(&self, branch: &Branch, number: usize) -> Option<Pending> {
        // Hidden behind any claim, else made after the latest release.
        let rank = |pending: &Pending| match *pending {
            Pending::Hidden { .. } => u64::MAX,
            Pending::After { lamport, .. } => lamport,
        };
        self.locks
            .claims_on(branch)
            .filter_map(|claim| self.behind(branch, claim, number))
            .max_by_key(rank)
    }

    /// Whether the delivered step `number`, made on `branch`, is pending behind `claim`, a claim covering it, and how.
    pub(crate) fn behind(&self, branch: &Branch, claim: &LockEntry, number: usize) -> Option<Pending> {
        let history = self.history;
        let step = &history.steps()[number];
        if !made_on(branch, step)
            || history.is_refused(step.id)
            || claim.holder() == (step.author, step.id.device)
            || !self.touches(number, claim.holds())
            || self.claim_had_seen(claim, number)
            || self.locks.is_beaten(claim, branch)
        {
            return None;
        }
        match self.locks.release_of(claim.id) {
            None => Some(Pending::Hidden { claim: claim.id }),
            Some(release) if step.lamport <= release.lamport => Some(Pending::After {
                claim: claim.id,
                lamport: release.lamport.saturating_add(1),
            }),
            Some(_) => None,
        }
    }

    /// Whether step `number`, or a step it brings in as a merge, touches an id of `held`.
    fn touches(&self, number: usize, held: &[DotRange]) -> bool {
        self.footprints[number].meets(held)
            || self
                .brought
                .get(&number)
                .is_some_and(|brought| brought.iter().any(|&other| self.footprints[other].meets(held)))
    }

    /// Whether `claim` had seen step `number`, by its parents.
    fn claim_had_seen(&self, claim: &LockEntry, number: usize) -> bool {
        let history = self.history;
        claim
            .parents
            .iter()
            .filter_map(|&parent| history.number(parent))
            .any(|parent| parent == number || history.has_seen(parent, number))
    }
}

/// Whether `step` was made on `branch` itself, rather than brought into it. A claim covers main or a branch that
/// started; a branch not started yet has no claims.
fn made_on(branch: &Branch, step: &Step<Primitives>) -> bool {
    match branch {
        Branch::Main => step.branch.is_none(),
        Branch::Id(id) => step.branch == Some(*id),
        Branch::From(_) => false,
    }
}

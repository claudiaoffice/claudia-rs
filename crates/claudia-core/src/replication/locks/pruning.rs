//! Which claims can be pruned (D3032): released where every member acknowledged it, so that nothing they decide can
//! still come.

use super::Locks;
use crate::replication::footprint_index::FootprintIndex;
use crate::replication::{Acknowledged, Branch, Dot, History, LockEntry, LockKind, Primitives};

/// The claims that can be pruned now, and the entries a store forgets with them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Prune {
    /// The claims pruned.
    pub(crate) claims: Vec<Dot>,
    /// The claims and their releases, each claim before its releases: a prune cut short leaves no release without its
    /// claim's place.
    pub(crate) entries: Vec<Dot>,
}

impl Locks {
    /// The claims that can no longer matter, given what each member device acknowledged, this one's included: a
    /// claim released where every member acknowledged the release, whose acknowledged steps and lock entries are all
    /// here (so no step stamped before the release, and no claim it beats, can still come), that made no step of
    /// `history` pending (those are kept for good) and beats no claim kept.
    pub(crate) fn prunable(
        &self,
        members: &[Acknowledged],
        history: &History<Primitives>,
        index: &FootprintIndex,
    ) -> Prune {
        let claims: Vec<Dot> = self
            .entries()
            .filter(|entry| matches!(entry.kind, LockKind::Claim { .. }))
            .filter(|claim| self.is_prunable(claim, members, history, index))
            .map(|claim| claim.id)
            .collect();
        let entries = claims
            .iter()
            .flat_map(|&claim| std::iter::once(claim).chain(self.releases_of(claim).map(|release| release.id)))
            .collect();
        Prune { claims, entries }
    }

    /// Whether `claim` can be pruned given what `members` acknowledged.
    fn is_prunable(
        &self,
        claim: &LockEntry,
        members: &[Acknowledged],
        history: &History<Primitives>,
        index: &FootprintIndex,
    ) -> bool {
        let (Some(release), Some(branch)) = (self.release_of(claim.id), self.branch(claim.id)) else {
            return false;
        };
        let acknowledged = members.iter().all(|member| {
            member.locks.contains(release.id)
                && history.version_vector().includes(&member.steps)
                && self.has_all(&member.locks)
        });
        let beats_one = self.claims_on(branch).any(|other| self.beats(claim, other));
        acknowledged && !beats_one && !self.made_pending(branch, claim, history, index)
    }

    /// Whether `claim`, on `branch`, made some step of `history` pending: then it is kept for good.
    fn made_pending(
        &self,
        branch: &Branch,
        claim: &LockEntry,
        history: &History<Primitives>,
        index: &FootprintIndex,
    ) -> bool {
        (0..history.steps().len()).any(|number| self.behind(branch, claim, number, history, index).is_some())
    }
}

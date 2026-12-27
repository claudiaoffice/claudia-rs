//! Which claims hold (P2P design, decisions 24 and 25): released or not, beaten or not, and what they refuse where a
//! step is made.

use super::Locks;
use crate::replication::{AuthorId, Branch, Dot, DotRange, Footprint, LockEntry, OpeningId};

/// A step about to be made, as its locks are checked where it is made: by whom, when, on which branch, and what it
/// touches.
pub(crate) struct Attempt<'a> {
    /// Its author in this opening.
    pub(crate) claimant: (AuthorId, OpeningId),
    /// The author's clock: "now" for a claim that may have expired.
    pub(crate) time: u64,
    /// The branch it is made on.
    pub(crate) branch: &'a Branch,
    /// What it touches.
    pub(crate) footprint: &'a Footprint,
}

impl Locks {
    /// Whether `claim` has no release here.
    pub(super) fn unreleased(&self, claim: &LockEntry) -> bool {
        self.release_of(claim.id).is_none()
    }

    /// Whether `claim`, on `branch`, holds now: it has no release here and did not lose (decision 24).
    pub(super) fn live(&self, claim: &LockEntry, branch: &Branch) -> bool {
        self.unreleased(claim) && !self.is_beaten(claim, branch)
    }

    /// The claims that hold on `branch` now: what the host shows as others' locks.
    pub(crate) fn claims<'a, 'b>(&'a self, branch: &'b Branch) -> impl Iterator<Item = &'a LockEntry> + use<'a, 'b> {
        self.every_claim_on(branch)
            .filter(move |claim| self.live(claim, branch))
    }

    /// The branch the claim `claim` covers, if it is a claim here with no release: one that may be released. A claim
    /// that lost may be released too.
    pub(crate) fn releasable(&self, claim: Dot) -> Option<Branch> {
        let entry = self.entry(claim)?;
        (entry.is_claim() && self.unreleased(entry)).then(|| self.branch(claim).cloned().unwrap_or(Branch::Main))
    }

    /// The claims here that count and have no release that does.
    pub(crate) fn unreleased_claims(&self) -> impl Iterator<Item = Dot> {
        let claims = self
            .entries()
            .filter(|entry| entry.is_claim() && !self.refused.contains(&entry.id));
        claims.filter(|claim| self.unreleased(claim)).map(|claim| claim.id)
    }

    /// The claims made in `opening` that have no release here, by any author, lost or not, each with its author: those
    /// a later opening recovering from a crash releases (D3074).
    pub(crate) fn unreleased_of(&self, opening: OpeningId) -> Vec<(AuthorId, Dot)> {
        self.entries()
            .filter(|entry| entry.is_claim() && entry.id.opening == opening && self.unreleased(entry))
            .map(|claim| (claim.author, claim.id))
            .collect()
    }

    /// The claim that refuses `attempt` where it is made (decision 25), if any: a live claim of another claimant,
    /// not older than `longest` at the attempt's time, that holds an id the attempt touches, or an id that
    /// `brought_touches` says a step it would bring in as a merge touches. That is asked only of a claim the attempt
    /// itself does not meet, since counting what a merge brings in walks the history. Expiry is the one difference
    /// from a pending step: a claim too old to refuse a step here still makes it pending everywhere until the
    /// release.
    pub(crate) fn refusing(
        &self,
        attempt: &Attempt<'_>,
        longest: u64,
        mut brought_touches: impl FnMut(&[DotRange]) -> bool,
    ) -> Option<Dot> {
        self.every_claim_on(attempt.branch)
            .filter(|claim| {
                claim.claimant() != attempt.claimant
                    && claim.time.saturating_add(longest) >= attempt.time
                    && self.live(claim, attempt.branch)
            })
            .find(|claim| attempt.footprint.meets(claim.holds()) || brought_touches(claim.holds()))
            .map(|claim| claim.id)
    }

    /// Whether `claim`, on `branch`, lost to another claim of it (decision 24): one of another claimant that holds an
    /// id it holds, stands before it, and was not released before it was made (its release, if here, is not stamped
    /// before it). Pairwise: a claim that lost may still beat another. A claimant's own claims never beat each other,
    /// so that a lock handed over to a new session before the old one's release keeps holding.
    pub(super) fn is_beaten(&self, claim: &LockEntry, branch: &Branch) -> bool {
        self.every_claim_on(branch).any(|other| self.beats(other, claim))
    }

    /// Whether the claim `winner` beats `claim`, of the same branch.
    pub(super) fn beats(&self, winner: &LockEntry, claim: &LockEntry) -> bool {
        winner.claimant() != claim.claimant()
            && winner.stamp() < claim.stamp()
            && winner
                .holds()
                .iter()
                .any(|&held| claim.holds().iter().any(|&mine| mine.overlaps(held)))
            && self
                .release_of(winner.id)
                .is_none_or(|release| release.lamport >= claim.lamport)
    }
}

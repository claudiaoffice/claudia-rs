//! The lock stream of a replica (D3032): the claims and releases it has, delivered in causal order beside the history.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{AuthorId, Branch, DeviceId, Dot, History, LockEntry, LockKind, Primitives, VersionVector};

/// A claim or release delivered, with the branch it covers.
#[derive(Debug, Clone)]
pub(crate) struct Delivered {
    pub(crate) entry: LockEntry,
    /// The branch a claim covers, derived from its parents as a step's would be: one branch only.
    pub(crate) branch: Branch,
}

/// The lock stream as one replica has it: the entries delivered and not pruned, those waiting for what they follow,
/// how far it has the entries of each device (pruned ones included, so that a pruned entry is never taken in again),
/// and the greatest Lamport timestamp it ever delivered.
#[derive(Debug, Clone, Default)]
pub(crate) struct Locks {
    delivered: BTreeMap<Dot, Delivered>,
    /// The releases of each claim released, by the claim: usually one, but its claimant and an owner may end it at
    /// once.
    releases: BTreeMap<Dot, Vec<Dot>>,
    version_vector: VersionVector,
    lamport: u64,
    buffer: Vec<LockEntry>,
}

impl Locks {
    /// Counts every entry up to `floor` as delivered, and its Lamport timestamp as seen: how far the pruned entries of
    /// a store went.
    pub(crate) fn raise_to(&mut self, floor: &LockFloor) {
        self.version_vector.join(&floor.version_vector);
        self.lamport = self.lamport.max(floor.lamport);
    }

    /// Delivers `entry`, read back from a store in the order it was delivered, unless a step it follows is not in
    /// `history`. Its claim, if it is a release, may be gone: a prune cut short.
    pub(crate) fn replay(&mut self, entry: LockEntry, history: &History<Primitives>) -> bool {
        let ready = !self.version_vector.contains(entry.id)
            && entry
                .parents
                .iter()
                .all(|&parent| history.version_vector().contains(parent));
        if ready {
            self.deliver(entry, history);
        }
        ready
    }

    /// The id of the next entry made on `device`.
    pub(crate) fn next_id(&self, device: DeviceId) -> Dot {
        Dot {
            device,
            counter: self.version_vector.last(device) + 1,
        }
    }

    /// Whether `entry` is here already, delivered, pruned or waiting.
    fn has(&self, entry: &LockEntry) -> bool {
        self.version_vector.contains(entry.id) || self.buffer.iter().any(|waiting| waiting.id == entry.id)
    }

    /// Whether `entry` can be delivered: it is the next of its device, its parents are in `history`, and a release's
    /// claim is here.
    fn is_ready(&self, entry: &LockEntry, history: &History<Primitives>) -> bool {
        let claim_here = match entry.kind {
            LockKind::Claim { .. } => true,
            LockKind::Release { claim } => self.version_vector.contains(claim),
        };
        entry.id.counter == self.version_vector.last(entry.id.device) + 1
            && entry
                .parents
                .iter()
                .all(|&parent| history.version_vector().contains(parent))
            && claim_here
    }

    /// Takes in `entry` and delivers every entry that is ready now, calling `persist` before each. Returns the
    /// entries delivered; when `persist` fails, that entry and those after it wait, and the error comes back with
    /// those delivered before it.
    pub(crate) fn receive<E>(
        &mut self,
        entry: Option<LockEntry>,
        history: &History<Primitives>,
        mut persist: impl FnMut(&LockEntry) -> Result<(), E>,
    ) -> Result<Vec<Dot>, (Vec<Dot>, E)> {
        if let Some(entry) = entry
            && !self.has(&entry)
        {
            self.buffer.push(entry);
        }
        let mut delivered = Vec::new();
        while let Some(index) = self.buffer.iter().position(|waiting| self.is_ready(waiting, history)) {
            if let Err(error) = persist(&self.buffer[index]) {
                return Err((delivered, error));
            }
            let entry = self.buffer.remove(index);
            delivered.push(entry.id);
            self.deliver(entry, history);
        }
        Ok(delivered)
    }

    /// Delivers `entry`, which is ready. A release whose claim was pruned is counted and not kept: it can matter to
    /// no one, and a peer sent it could never deliver it.
    pub(crate) fn deliver(&mut self, entry: LockEntry, history: &History<Primitives>) {
        self.version_vector.advance_to(entry.id);
        self.lamport = self.lamport.max(entry.lamport);
        if let LockKind::Release { claim } = entry.kind {
            if !self.delivered.contains_key(&claim) {
                return;
            }
            self.releases.entry(claim).or_default().push(entry.id);
        }
        let branch = branch_of(&entry.parents, history);
        self.delivered.insert(entry.id, Delivered { entry, branch });
    }

    /// The entry `id`, if it is delivered and not pruned.
    pub(crate) fn entry(&self, id: Dot) -> Option<&LockEntry> {
        self.delivered.get(&id).map(|delivered| &delivered.entry)
    }

    /// Every entry delivered and not pruned, by id.
    pub(crate) fn entries(&self) -> impl Iterator<Item = &LockEntry> {
        self.delivered.values().map(|delivered| &delivered.entry)
    }

    /// The release of `claim` that counts, if one is here: of two releases at once, the one with the smaller stamp,
    /// so that every replica takes the same.
    pub(crate) fn release_of(&self, claim: Dot) -> Option<&LockEntry> {
        self.releases_of(claim).min_by_key(|release| release.stamp())
    }

    /// Every release of `claim` here.
    pub(crate) fn releases_of(&self, claim: Dot) -> impl Iterator<Item = &LockEntry> {
        self.releases
            .get(&claim)
            .into_iter()
            .flatten()
            .filter_map(|&release| self.entry(release))
    }

    /// The claims that cover `branch`, released or not, each with the claims of the same branch.
    pub(crate) fn claims_on<'a, 'b>(&'a self, branch: &'b Branch) -> impl Iterator<Item = &'a LockEntry> + use<'a, 'b> {
        self.delivered
            .values()
            .filter(move |delivered| &delivered.branch == branch)
            .map(|delivered| &delivered.entry)
            .filter(|entry| matches!(entry.kind, LockKind::Claim { .. }))
    }

    /// The branch the entry `id` covers.
    pub(crate) fn branch(&self, id: Dot) -> Option<&Branch> {
        self.delivered.get(&id).map(|delivered| &delivered.branch)
    }

    /// Whether `claim`, on `branch`, lost to another claim of it (P2P design, decision 24): one of another claimant
    /// that holds an id it holds, stands before it, and was not released before it was made (its release, if here, is
    /// not stamped before it). Pairwise: a claim that lost may still beat another. A claimant's own claims never beat
    /// each other, so that a lock handed over to a new session before the old one's release keeps holding.
    pub(crate) fn is_beaten(&self, claim: &LockEntry, branch: &Branch) -> bool {
        self.claims_on(branch).any(|other| self.beats(other, claim))
    }

    /// Whether the claim `winner` beats `claim`, of the same branch.
    pub(crate) fn beats(&self, winner: &LockEntry, claim: &LockEntry) -> bool {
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

    /// The claims that block a step of `author` on `device` on `branch` made at `now` (P2P design, decision 25): of
    /// another claimant, not lost, not released, and not older than `longest`.
    pub(crate) fn blocking<'a>(
        &'a self,
        branch: &'a Branch,
        claimant: (AuthorId, DeviceId),
        now: u64,
        longest: u64,
    ) -> impl Iterator<Item = &'a LockEntry> + 'a {
        self.claims_on(branch).filter(move |claim| {
            claim.claimant() != claimant
                && self.release_of(claim.id).is_none()
                && claim.time.saturating_add(longest) >= now
                && !self.is_beaten(claim, branch)
        })
    }

    /// Forgets the claims `pruned` and their releases (D3032); they stay counted as delivered.
    pub(crate) fn prune(&mut self, pruned: &[Dot]) {
        for claim in pruned {
            for release in self.releases.remove(claim).unwrap_or_default() {
                self.delivered.remove(&release);
            }
            self.delivered.remove(claim);
        }
    }

    /// How far the stream goes, pruned entries included.
    pub(crate) fn floor(&self) -> LockFloor {
        LockFloor {
            version_vector: self.version_vector.clone(),
            lamport: self.lamport,
        }
    }

    /// Whether every entry counted in `version_vector` is here, delivered or pruned.
    pub(crate) fn has_all(&self, version_vector: &VersionVector) -> bool {
        self.version_vector.includes(version_vector)
    }

    /// The greatest Lamport timestamp of an entry delivered, pruned ones included.
    pub(crate) fn lamport(&self) -> u64 {
        self.lamport
    }

    /// How many entries wait for what they follow.
    pub(crate) fn buffered(&self) -> usize {
        self.buffer.len()
    }
}

/// How far a lock stream went: the last counter of each device and the greatest Lamport timestamp, of the entries
/// pruned too. A store keeps it when it prunes, so that an id is never used twice and no step made later is stamped
/// at or before a pruned release.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockFloor {
    /// The last counter of each device.
    pub version_vector: VersionVector,
    /// The greatest Lamport timestamp.
    pub lamport: u64,
}

/// The branch that an entry or a step with `parents` is on, derived as a step's (agreed on Taiga #1014): that of its
/// first parent, main when it has none. Every head of a branch that started is a step of it, so every parent of an
/// honest claim names the same branch.
pub(crate) fn branch_of(parents: &[Dot], history: &History<Primitives>) -> Branch {
    parents
        .first()
        .and_then(|&parent| history.number(parent))
        .and_then(|number| history.steps()[number].branch)
        .map_or(Branch::Main, Branch::Id)
}

//! The lock stream of a replica (D3032): the claims and releases it has, delivered in causal order beside the history,
//! and every question asked of them (P2P design, decisions 22–25): which claims hold, what they refuse where a step is
//! made (`rule`), which steps are pending (`pending`) and which claims can be pruned (`pruning`). It reads the history
//! and the footprint index it is given, never a branch view.

mod pending;
mod pruning;
mod rule;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

pub use pending::Pending;
pub(crate) use pruning::Prune;
pub(crate) use rule::Attempt;

use super::undelivered::{Missing, Readiness, Source, Undelivered};
use super::{Branch, Dot, History, LockEntry, LockKind, OpeningId, Primitives, ReplayError, Rights, VersionVector};
use crate::storage::{Opened, OverLimit};

/// A claim or release delivered, with the branch it covers.
#[derive(Debug, Clone)]
pub(crate) struct Delivered {
    pub(crate) entry: LockEntry,
    /// The branch a claim covers, derived from its parents as a step's would be: one branch only.
    pub(crate) branch: Branch,
}

/// The lock stream as one replica has it: the entries delivered and not pruned, those waiting for what they follow,
/// how far it has the entries of each opening (pruned ones included, so that a pruned entry is never taken in again),
/// and the greatest Lamport timestamp it ever delivered.
#[derive(Debug, Clone, Default)]
pub(crate) struct Locks {
    delivered: BTreeMap<Dot, Delivered>,
    /// The releases of each claim released, by the claim: usually one, but its claimant and an owner may end it at
    /// once.
    releases: BTreeMap<Dot, Vec<Dot>>,
    /// The entries the rights check refuses: kept and passed on, but a claim among them holds nothing, and a release lets
    /// nothing go.
    refused: BTreeSet<Dot>,
    /// The entries of openings that a cut-off is about (D3197): a claim among them holds nothing, unless its author's own
    /// release is among them too and counts. No later release brings it back.
    cut_off: BTreeSet<Dot>,
    version_vector: VersionVector,
    lamport: u64,
    /// The entries that are here and wait for what they follow.
    undelivered: Undelivered,
}

impl Locks {
    /// Counts every entry up to `floor` as delivered, and its Lamport timestamp as seen: how far the pruned entries of
    /// a store went.
    pub(crate) fn raise_to(&mut self, floor: &LockFloor) {
        self.version_vector.join(&floor.version_vector);
        self.lamport = self.lamport.max(floor.lamport);
    }

    /// The lock stream that `entries`, read back from a store in its order, make after `history`'s steps, each checked by
    /// `rights`. Those that `floor` counts had all been delivered as the store last pruned: the claims go first, as a
    /// release may stand before its claim, and one whose claim was pruned is only counted.
    ///
    /// # Errors
    ///
    /// The first entry that comes before the one before it in its opening, or a second time.
    pub(crate) fn replay(
        entries: Vec<(Dot, Opened<LockEntry>)>,
        floor: Option<&LockFloor>,
        history: &History<Primitives>,
        rights: &impl Rights<Primitives>,
    ) -> Result<Self, ReplayError> {
        let mut locks = Self::default();
        let counted = |id: Dot| floor.is_some_and(|floor| floor.version_vector.contains(id));
        let (before, since): (Vec<_>, Vec<_>) = entries.into_iter().partition(|&(id, _)| counted(id));
        let read = |(_, entry)| match entry {
            Opened::Read(entry) => Some(entry),
            Opened::Waits | Opened::Never => None,
        };
        let (claims, releases): (Vec<LockEntry>, Vec<LockEntry>) =
            before.into_iter().filter_map(read).partition(LockEntry::is_claim);
        for entry in claims.into_iter().chain(releases) {
            if locks.delivered.contains_key(&entry.id) {
                return Err(ReplayError { step: entry.id });
            }
            locks.deliver(entry, history, rights);
        }
        if let Some(floor) = floor {
            locks.raise_to(floor);
        }
        let mut here = locks.version_vector.clone();
        let mut held = BTreeMap::new();
        for (id, entry) in since {
            if id.counter != here.last(id.opening) + 1 {
                return Err(ReplayError { step: id });
            }
            here.advance_to(id);
            held.insert(id, entry);
            let Ok(_) = locks.receive(&[id], history, rights, &mut held);
        }
        Ok(locks)
    }

    /// The id of the next entry made in `opening`.
    pub(crate) fn next_id(&self, opening: OpeningId) -> Dot {
        Dot {
            opening,
            counter: self.version_vector.last(opening) + 1,
        }
    }

    /// Whether `entry` can be delivered: it is the next of its opening, its parents are in `history`, and a release's
    /// claim is here.
    pub(crate) fn readiness(&self, entry: &LockEntry, history: &History<Primitives>) -> Readiness {
        let counter = self.version_vector.last(entry.id.opening) + 1;
        if entry.id.counter < counter {
            return Readiness::Never;
        }
        if entry.id.counter > counter {
            return Readiness::Lacks(Missing::Lock(Dot {
                opening: entry.id.opening,
                counter: entry.id.counter - 1,
            }));
        }
        if OverLimit::check_parents(entry.parents.len()).is_err() {
            return Readiness::Never;
        }
        let steps = history.version_vector();
        if let Some(&parent) = entry.parents.iter().find(|&&parent| !steps.contains(parent)) {
            return Readiness::Lacks(Missing::Step(parent));
        }
        match entry.kind {
            LockKind::Release { claim } if !self.version_vector.contains(claim) => {
                Readiness::Lacks(Missing::Lock(claim))
            }
            LockKind::Claim { .. } | LockKind::Release { .. } => Readiness::Ready,
        }
    }

    /// Takes in that the entries `ids` came, in this order, to be looked at later.
    pub(crate) fn came(&mut self, ids: &[Dot]) {
        for &id in ids {
            self.undelivered.came(id);
        }
    }

    /// Takes in the entries `ids`, in this order, which `source` has, and delivers every entry that can be. Returns the
    /// entries delivered; when `source` fails, the error comes back with those delivered before.
    pub(crate) fn receive<S: Source<LockEntry>>(
        &mut self,
        ids: &[Dot],
        history: &History<Primitives>,
        rights: &impl Rights<Primitives>,
        source: &mut S,
    ) -> Result<Vec<Dot>, (Vec<Dot>, S::Error)> {
        self.came(ids);
        let mut delivered = Vec::new();
        while let Some(id) = self.undelivered.first() {
            let entry = match source.take(id) {
                Ok(Opened::Read(entry)) => entry,
                Ok(Opened::Waits) => {
                    let opening = Missing::Opening(id.opening);
                    self.undelivered.looked_at(id, Readiness::Lacks(opening));
                    continue;
                }
                Ok(Opened::Never) => {
                    self.undelivered.looked_at(id, Readiness::Never);
                    continue;
                }
                Err(error) => return Err((delivered, error)),
            };
            let ready = self.readiness(&entry, history);
            self.undelivered.looked_at(id, ready);
            if ready == Readiness::Ready {
                delivered.push(id);
                self.deliver(entry, history, rights);
            } else {
                source.put_back(entry);
            }
        }
        Ok(delivered)
    }

    /// It may be known now who opened what was not known: the entries that wait for that are looked at again as the next come.
    pub(crate) fn openings_judged(&mut self, openings: &[OpeningId]) {
        self.undelivered.openings_judged(openings);
    }

    /// What `openings` made is gone: none of these entries was delivered.
    pub(crate) fn openings_dropped(&mut self, openings: &BTreeSet<OpeningId>) {
        self.undelivered.dropped(openings);
    }

    /// The step `step` was delivered, up to its dot `last`: the entries that follow it are to be looked at again.
    pub(crate) fn step_delivered(&mut self, step: Dot, last: Dot) {
        self.undelivered.delivered(Missing::Step(step), Missing::Step(last));
    }

    /// Delivers `entry`, which is ready, checked by `rights`. A release whose claim was pruned is counted and not kept: it can matter to
    /// no one, and a peer sent it could never deliver it.
    pub(crate) fn deliver(
        &mut self,
        entry: LockEntry,
        history: &History<Primitives>,
        rights: &impl Rights<Primitives>,
    ) {
        self.version_vector.advance_to(entry.id);
        self.undelivered
            .delivered(Missing::Lock(entry.id), Missing::Lock(entry.id));
        self.lamport = self.lamport.max(entry.lamport);
        if let LockKind::Release { claim } = entry.kind {
            if !self.delivered.contains_key(&claim) {
                return;
            }
            self.releases.entry(claim).or_default().push(entry.id);
        }
        if !rights.allows_lock(&entry) {
            self.refused.insert(entry.id);
        }
        if rights.is_cut_off(&entry) {
            self.cut_off.insert(entry.id);
        }
        // An entry after nothing, which no honest claim is once a document has its creating step, counts on main.
        let branch = branch_of(&entry.parents, history).unwrap_or(Branch::Main);
        self.delivered.insert(entry.id, Delivered { entry, branch });
    }

    /// Judges every entry again by `rights` (D3197), and says whether one counts now that did not, or the other way round.
    pub(crate) fn judge_again(&mut self, rights: &impl Rights<Primitives>) -> bool {
        let ids = |keep: &dyn Fn(&LockEntry) -> bool| -> BTreeSet<Dot> {
            self.entries()
                .filter(|entry| keep(entry))
                .map(|entry| entry.id)
                .collect()
        };
        let before = ids(&|entry| !self.counts(entry));
        let refused = ids(&|entry| !rights.allows_lock(entry));
        let cut_off = ids(&|entry| rights.is_cut_off(entry));
        self.refused = refused;
        self.cut_off = cut_off;
        before
            != self
                .entries()
                .filter(|entry| !self.counts(entry))
                .map(|entry| entry.id)
                .collect()
    }

    /// Whether `entry` has any effect: it is not refused, nor a claim that ended with a cut-off.
    fn counts(&self, entry: &LockEntry) -> bool {
        !self.refused.contains(&entry.id) && !self.ended_with_a_cut_off(entry)
    }

    /// Whether `entry` is a claim a cut-off is about that its author had not released.
    fn ended_with_a_cut_off(&self, entry: &LockEntry) -> bool {
        let own = |release: &LockEntry| release.author == entry.author && self.cut_off.contains(&release.id);
        entry.is_claim() && self.cut_off.contains(&entry.id) && !self.releases_of(entry.id).any(own)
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
    fn release_of(&self, claim: Dot) -> Option<&LockEntry> {
        self.releases_of(claim).min_by_key(|release| release.stamp())
    }

    /// Every release of `claim` here, but those refused.
    fn releases_of(&self, claim: Dot) -> impl Iterator<Item = &LockEntry> {
        self.releases
            .get(&claim)
            .into_iter()
            .flatten()
            .filter(|release| !self.refused.contains(release))
            .filter_map(|&release| self.entry(release))
    }

    /// The claims that cover `branch` and count, released or not.
    fn every_claim_on<'a, 'b>(&'a self, branch: &'b Branch) -> impl Iterator<Item = &'a LockEntry> + use<'a, 'b> {
        self.delivered
            .values()
            .filter(move |delivered| &delivered.branch == branch)
            .map(|delivered| &delivered.entry)
            .filter(|entry| entry.is_claim() && self.counts(entry))
    }

    /// The branch the entry `id` covers.
    fn branch(&self, id: Dot) -> Option<&Branch> {
        self.delivered.get(&id).map(|delivered| &delivered.branch)
    }

    /// Forgets the claims `pruned` and their releases (D3032); they stay counted as delivered.
    pub(crate) fn prune(&mut self, pruned: &[Dot]) {
        for claim in pruned {
            for release in self.releases.remove(claim).unwrap_or_default() {
                self.delivered.remove(&release);
                self.refused.remove(&release);
                self.cut_off.remove(&release);
            }
            self.delivered.remove(claim);
            self.refused.remove(claim);
            self.cut_off.remove(claim);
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
    fn has_all(&self, version_vector: &VersionVector) -> bool {
        self.version_vector.includes(version_vector)
    }

    /// The greatest Lamport timestamp of an entry delivered, pruned ones included.
    pub(crate) fn lamport(&self) -> u64 {
        self.lamport
    }

    /// The ids of the entries that wait for what they follow.
    pub(crate) fn undelivered(&self) -> impl Iterator<Item = Dot> + '_ {
        self.undelivered.ids()
    }

    /// How many entries lack a step or lock entry that is not here.
    pub(crate) fn lacking(&self) -> usize {
        self.undelivered.lacking()
    }

    /// How many entries wait for what they follow.
    pub(crate) fn buffered(&self) -> usize {
        self.undelivered.len()
    }
}

/// How far a lock stream went: the last counter of each opening and the greatest Lamport timestamp, of the entries
/// pruned too. A store keeps it when it prunes, so that an id is never used twice and no step made later is stamped
/// at or before a pruned release.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockFloor {
    /// The last counter of each opening.
    pub version_vector: VersionVector,
    /// The greatest Lamport timestamp.
    pub lamport: u64,
}

/// The branch that an entry or a step with `parents` is on, derived as a step's (agreed on Taiga #1014): that of its
/// first parent; none when it has no parents delivered. Every head of a branch that started is a step of it, so every
/// parent of an honest claim names the same branch.
pub(crate) fn branch_of(parents: &[Dot], history: &History<Primitives>) -> Option<Branch> {
    let number = history.number(*parents.first()?)?;
    Some(history.branch_of_step(&history.steps()[number]))
}

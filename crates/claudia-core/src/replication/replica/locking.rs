//! A replica's locks (P2P design, decisions 22–25; D3032): claims and releases made, received and checked.

use super::{MakeError, ReceiveError, Replica};
use crate::replication::locks::{Attempt, branch_of};
use crate::replication::{Acknowledged, AuthorId, Branch, Dot, DotRange, Footprint, LockEntry, LockKind, LockTimes};
use crate::storage::{SealedLock, Store, seal};

impl<S: Store> Replica<S> {
    /// Claims the ids `holds` on `branch` for `author` on this device (P2P design, decision 23): makes a claim after
    /// the branch's heads, stores it, then delivers it. Returns the claim, to be sent to the others. Which ids, such
    /// as n words on each side of a cursor, is the domain's. A claim covers its branch only; the claimant may go on
    /// editing there, and others' steps that touch what it holds are refused where made and pending everywhere else
    /// until the release.
    ///
    /// # Errors
    ///
    /// When someone else holds one of the ids already (the author's program refuses a held part); when the branch is
    /// not started yet, or none of its own steps is applied ([`MakeError::Unstarted`]): a claim covers the branch of
    /// its parents, which would be another; when the store fails. Then no claim is made.
    pub fn claim(
        &mut self,
        author: AuthorId,
        time: u64,
        branch: &Branch,
        holds: Vec<DotRange>,
    ) -> Result<&LockEntry, MakeError<S::Error>> {
        if matches!(branch, Branch::From(_)) || branch_of(&self.heads(branch), &self.history) != *branch {
            return Err(MakeError::Unstarted);
        }
        let footprint = Footprint {
            places: holds.clone(),
            ..Footprint::default()
        };
        self.check_free(author, time, branch, &[], &footprint)
            .map_err(|claim| MakeError::Held { claim })?;
        self.make_lock(author, time, branch, LockKind::Claim { holds })
    }

    /// Releases `claim` (P2P design, decision 25): makes a release after the heads of the branch the claim covers, so
    /// that it follows the result of the claim's lock session, stores it, then delivers it. Pending steps behind the
    /// claim show from then on, as made after the release. Returns the release, to be sent to the others.
    ///
    /// # Errors
    ///
    /// When the claim is not here or released already; when the store fails. Then nothing is released.
    pub fn release(&mut self, author: AuthorId, time: u64, claim: Dot) -> Result<&LockEntry, MakeError<S::Error>> {
        let Some(branch) = self.locks.releasable(claim) else {
            return Err(MakeError::NotHeld);
        };
        self.make_lock(author, time, &branch, LockKind::Release { claim })
    }

    /// The heads of `branch`.
    fn heads(&mut self, branch: &Branch) -> Vec<Dot> {
        self.branches
            .view(branch, &self.history, &self.locks)
            .heads()
            .iter()
            .copied()
            .collect()
    }

    /// Makes, stores and delivers a lock entry of `kind` after the heads of `branch`. It is ready at once, so it
    /// never waits: an entry whose store failed was not made.
    fn make_lock(
        &mut self,
        author: AuthorId,
        time: u64,
        branch: &Branch,
        kind: LockKind,
    ) -> Result<&LockEntry, MakeError<S::Error>> {
        let entry = LockEntry {
            id: self.locks.next_id(self.history.device()),
            author,
            time,
            parents: self.heads(branch),
            lamport: self.history.tick(),
            kind,
        };
        self.store
            .append_lock(SealedLock::seal(&entry))
            .map_err(MakeError::Store)?;
        let id = entry.id;
        self.locks.deliver(entry, &self.history);
        self.branches.take_locks(&self.history, &self.locks);
        self.locks.entry(id).ok_or(MakeError::NotHeld)
    }

    /// Takes in a claim or release from another replica: stores every entry it makes ready before delivering it, as
    /// [`Replica::receive`] does for steps. An entry waits until the steps it follows and, for a release, its claim are
    /// here; one here already, or pruned, is ignored. Returns the ids of the entries delivered.
    ///
    /// # Errors
    ///
    /// When the store fails: the entry it failed on and those after it wait; those delivered before are named.
    pub fn receive_lock(&mut self, entry: LockEntry) -> Result<Vec<Dot>, ReceiveError<S::Error>> {
        self.deliver_locks(Some(entry))
    }

    /// Takes in `entry`, if any, and delivers every lock entry ready, stored first; then raises the clock and makes
    /// again the branches whose pending steps changed.
    pub(super) fn deliver_locks(&mut self, entry: Option<LockEntry>) -> Result<Vec<Dot>, ReceiveError<S::Error>> {
        let store = &mut self.store;
        let result = self
            .locks
            .receive(entry, &self.history, |entry| store.append_lock(SealedLock::seal(entry)));
        self.history.witness(self.locks.lamport());
        let delivered = match &result {
            Ok(delivered) | Err((delivered, _)) => delivered,
        };
        if !delivered.is_empty() {
            self.branches.take_locks(&self.history, &self.locks);
        }
        result.map_err(|(delivered, error)| ReceiveError { delivered, error })
    }

    /// The claims that hold on `branch` now: not released and not lost (P2P design, decision 24), each with what it
    /// holds; what the host shows as others' locks, and what refuses their steps.
    pub fn claims(&self, branch: &Branch) -> Vec<&LockEntry> {
        self.locks.claims(branch).collect()
    }

    /// The claims and releases this replica has and has not pruned, by id: what a peer that lacks them is sent.
    pub fn lock_entries(&self) -> Vec<&LockEntry> {
        self.locks.entries().collect()
    }

    /// What this device has, to acknowledge to the others (D3032): how far it has the steps and the lock entries.
    #[must_use]
    pub fn acknowledged(&self) -> Acknowledged {
        Acknowledged {
            steps: self.history.version_vector().clone(),
            locks: self.locks.floor().version_vector,
        }
    }

    /// Prunes the claims that can no longer matter, with their releases (D3032), given what each member device of
    /// the document acknowledged, this one's included: a claim released where every member acknowledged the release,
    /// whose acknowledged steps are all here (so no step stamped before the release can still come), that made no
    /// step pending (those are kept for good) and beats no claim kept. The store forgets them, keeping how far the
    /// lock stream went. Returns the claims pruned.
    ///
    /// # Errors
    ///
    /// When the store fails; then nothing is pruned.
    pub fn prune_locks(&mut self, members: &[Acknowledged]) -> Result<Vec<Dot>, S::Error> {
        let prune = self.locks.prunable(members, &self.history, self.branches.index());
        if prune.claims.is_empty() {
            return Ok(Vec::new());
        }
        self.store.prune_locks(&prune.entries, &seal(&self.locks.floor()))?;
        self.locks.prune(&prune.claims);
        self.branches.take_locks(&self.history, &self.locks);
        Ok(prune.claims)
    }

    /// How many lock entries wait for what they follow.
    #[must_use]
    pub fn locks_buffered(&self) -> usize {
        self.locks.buffered()
    }

    /// How long lock sessions last, as the host set them.
    #[must_use]
    pub fn lock_times(&self) -> LockTimes {
        self.lock_times
    }

    /// Sets how long lock sessions last (D3028), from the host's settings.
    pub fn set_lock_times(&mut self, times: LockTimes) {
        self.lock_times = times;
    }

    /// Whether a step of `author` on this device on `branch` at `now`, with `footprint`, merging `merged`, is free of
    /// others' locks; else the claim that holds it.
    pub(super) fn check_free(
        &mut self,
        author: AuthorId,
        now: u64,
        branch: &Branch,
        merged: &[Branch],
        footprint: &Footprint,
    ) -> Result<(), Dot> {
        let attempt = Attempt {
            claimant: (author, self.history.device()),
            time: now,
            branch,
            footprint,
        };
        let (branches, history, locks) = (&mut self.branches, &self.history, &self.locks);
        let mut brought: Option<Vec<usize>> = None;
        let brought_touches = |held: &[DotRange]| {
            let brought = brought.get_or_insert_with(|| branches.bringing_in(branch, merged, history, locks));
            brought
                .iter()
                .any(|&number| branches.index().footprint(number).meets(held))
        };
        match locks.refusing(&attempt, self.lock_times.longest, brought_touches) {
            Some(claim) => Err(claim),
            None => Ok(()),
        }
    }
}

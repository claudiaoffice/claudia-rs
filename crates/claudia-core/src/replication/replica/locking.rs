//! A replica's locks (P2P design, decisions 22–25; D3032): claims and releases made, received and checked.

use super::{Came, MakeError, ReceiveError, Received, Replica, open_lock};
use crate::replication::{
    Acknowledged, AuthorId, Branch, Dot, DotRange, Footprint, LockEntry, LockKind, LockTimes, Primitives, Rights,
};
use crate::storage::{Envelope, NotSealed, Opened, OverLimit, SealedLock, Store, seal};

/// Where the lock entries of an opening begin at one moment ([`Replica::lock_mark`]): the id the next one takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockMark(Dot);

impl<S: Store> Replica<S> {
    /// Claims the ids `holds` on `branch` for `author` in this opening (P2P design, decision 23): makes a claim after
    /// the branch's heads, stores it, then delivers it. Returns the claim, to be sent to the others. Which ids, such
    /// as n words on each side of a cursor, is the domain's. A claim covers its branch only; the claimant may go on
    /// editing there, and others' steps that touch what it holds are refused where made and pending everywhere else
    /// until the release.
    ///
    /// # Errors
    ///
    /// When someone else holds one of the ids already (the author's program refuses a held part); before the creating
    /// step is here ([`MakeError::NoDocument`]); when the branch is not started yet, or none of its own steps is
    /// applied ([`MakeError::Unstarted`]): a claim covers the branch of its parents, which would be another; when the
    /// store fails. Then no claim is made.
    pub fn claim(
        &mut self,
        author: AuthorId,
        time: u64,
        branch: &Branch,
        holds: Vec<DotRange>,
    ) -> Result<&LockEntry, MakeError<S::Error>> {
        if self.replicated.history().creating_step().is_none() {
            return Err(MakeError::NoDocument);
        }
        if !self.replicated.is_started(branch) {
            return Err(MakeError::Unstarted);
        }
        let footprint = Footprint {
            places: holds.clone(),
            ..Footprint::default()
        };
        self.replicated
            .check_free(author, time, branch, &[], &footprint)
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
        let Some(branch) = self.replicated.locks().releasable(claim) else {
            return Err(MakeError::NotHeld);
        };
        self.make_lock(author, time, &branch, LockKind::Release { claim })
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
        let entry = self.replicated.next_lock_entry(author, time, branch, kind);
        // Refused after it took a tick of the clock: a timestamp never used leaves no gap anyone counts (D3163).
        OverLimit::check_parents(entry.parents.len()).map_err(MakeError::Limit)?;
        let (envelope, sealed) = match self.seals.clone() {
            None => (Envelope::of_lock(entry.id), SealedLock::seal(&entry)),
            Some(seals) => {
                let (_, previous) = self.hashes_before(&*seals)?;
                let sealed = seals.lock(&entry, previous).map_err(MakeError::NotSealed)?;
                let envelope = self.keeper.read_lock(&sealed);
                (envelope.map_err(|_| MakeError::NotSealed(NotSealed))?, sealed)
            }
        };
        OverLimit::check_bytes(sealed.bytes.len()).map_err(MakeError::Limit)?;
        self.keeper.keep_made_lock(envelope, sealed).map_err(MakeError::Store)?;
        self.replicated.deliver_made_lock(entry).ok_or(MakeError::NotHeld)
    }

    /// Takes in a claim or release from another replica, as [`Replica::receive_lock_as_it_came`] does. Returns the ids of the
    /// entries delivered.
    ///
    /// # Errors
    ///
    /// When the store fails: see [`ReceiveError`].
    pub fn receive_lock(
        &mut self,
        entry: LockEntry,
        rights: &impl Rights<Primitives>,
    ) -> Result<Vec<Dot>, ReceiveError<S::Error>> {
        let sealed = SealedLock::seal(&entry);
        self.receive_lock_as_it_came(entry, sealed, rights)
            .map(|received| received.locks_delivered)
    }

    /// Takes in `entry`, a claim or release from another replica, which came as `sealed`: keeps it as it came, once the entry
    /// before it in its opening is kept, then delivers every entry that can be, checked by `rights`: one whose steps, and for a
    /// release whose claim, are delivered. One here already, or pruned, is ignored, and one of this opening is as in
    /// [`Replica::receive_as_it_came`].
    ///
    /// # Errors
    ///
    /// When the store fails: see [`ReceiveError`].
    pub fn receive_lock_as_it_came(
        &mut self,
        entry: LockEntry,
        sealed: SealedLock,
        rights: &impl Rights<Primitives>,
    ) -> Result<Received, ReceiveError<S::Error>> {
        let of_this_opening = entry.id.opening == self.replicated.history().opening();
        let names_what_is_not_made = self.replicated.names_what_is_not_made(&entry.parents)
            || matches!(entry.kind, LockKind::Release { claim } if self.replicated.is_claim_not_made(claim));
        if of_this_opening && !self.replicated.can_deliver_lock(&entry) || names_what_is_not_made {
            return Ok(Received::default());
        }
        let Ok(envelope) = self.keeper.read_lock(&sealed) else {
            return Ok(Received::default());
        };
        let kept = self.keeper.keep_lock(envelope, sealed);
        let came = if self.keeper.just_kept(&envelope) {
            Came::Lock(entry)
        } else {
            Came::UnreadLock
        };
        self.deliver_kept(kept, came, rights)
    }

    /// Takes in the lock entry `sealed` as [`Replica::receive_sealed`] takes in a step.
    ///
    /// # Errors
    ///
    /// When the store fails: see [`ReceiveError`].
    pub fn receive_sealed_lock(
        &mut self,
        sealed: SealedLock,
        rights: &impl Rights<Primitives>,
    ) -> Result<Received, ReceiveError<S::Error>> {
        if let Ok(Opened::Read(entry)) = open_lock(self.seals.as_deref(), &sealed) {
            return self.receive_lock_as_it_came(entry, sealed, rights);
        }
        let ours = self.is_of_this_opening(sealed.id);
        let Some(envelope) = self.keeper.read_lock(&sealed).ok().filter(|_| !ours) else {
            return Ok(Received::default());
        };
        let kept = self.keeper.keep_lock(envelope, sealed);
        self.deliver_kept(kept, Came::UnreadLock, rights)
    }

    /// The claims that hold on `branch` now: not released and not lost (P2P design, decision 24), each with what it
    /// holds; what the host shows as others' locks, and what refuses their steps.
    pub fn claims(&self, branch: &Branch) -> Vec<&LockEntry> {
        let branch = self.replicated.resolve(branch);
        self.replicated.locks().claims(&branch).collect()
    }

    /// The claims here, lost or not, that nobody released who may: those refused hold nothing and are none of them.
    #[must_use]
    pub fn unreleased_claims(&self) -> Vec<Dot> {
        self.replicated.locks().unreleased_claims().collect()
    }

    /// The claims and releases this replica has and has not pruned, by id: what a peer that lacks them is sent.
    pub fn lock_entries(&self) -> Vec<&LockEntry> {
        self.replicated.locks().entries().collect()
    }

    /// Where the lock entries this opening makes from now on begin: a mark to take before a call, so that
    /// [`Replica::lock_entries_since`] hands out what the call made, failures included.
    #[must_use]
    pub fn lock_mark(&self) -> LockMark {
        LockMark(self.replicated.locks().next_id(self.replicated.history().opening()))
    }

    /// The lock entries this opening made since `mark`, in the order made, each stored before it was delivered: what
    /// is to be sent to the others (#1088). Only this opening makes entries of its own, so a received one is never
    /// among them, and none is pruned between a mark and this read within one call.
    #[must_use]
    pub fn lock_entries_since(&self, mark: LockMark) -> Vec<LockEntry> {
        let LockMark(first) = mark;
        self.replicated
            .locks()
            .entries()
            .filter(|entry| entry.id.opening == first.opening && entry.id.counter >= first.counter)
            .cloned()
            .collect()
    }

    /// What this device has, to acknowledge to the others (D3032): how far it has the steps and the lock entries.
    #[must_use]
    pub fn acknowledged(&self) -> Acknowledged {
        Acknowledged {
            steps: self.replicated.history().version_vector().clone(),
            locks: self.replicated.locks().floor().version_vector,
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
        let prune = self.replicated.prunable(members);
        if prune.claims.is_empty() {
            return Ok(Vec::new());
        }
        self.keeper
            .store_mut()
            .prune_locks(&prune.entries, &seal(&self.replicated.locks().floor()))?;
        self.replicated.prune(&prune.claims);
        Ok(prune.claims)
    }

    /// The ids of the lock entries that are kept and wait for what they follow.
    pub fn undelivered_locks(&self) -> impl Iterator<Item = Dot> + '_ {
        self.replicated.locks().undelivered()
    }

    /// How many lock entries are kept and wait for what they follow.
    #[must_use]
    pub fn locks_buffered(&self) -> usize {
        self.replicated.locks().buffered()
    }

    /// How long lock sessions last, as the host set them.
    #[must_use]
    pub fn lock_times(&self) -> LockTimes {
        self.replicated.lock_times()
    }

    /// Sets how long lock sessions last (D3028), from the host's settings.
    pub fn set_lock_times(&mut self, times: LockTimes) {
        self.replicated.set_lock_times(times);
    }
}

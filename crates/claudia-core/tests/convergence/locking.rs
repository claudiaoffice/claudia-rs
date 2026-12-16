//! Locks in the convergence harness (P2P design, decisions 22–25): claims, releases, and the lock entries a peer
//! passes on.

use std::fmt::Debug;

use claudia_core::replication::{Branch, Dot, DotRange, LockEntry, MakeError, Replica};
use claudia_core::storage::Store;

use super::WRITER;

/// Claims `holds` on the branch `on` as the writer; `None` when there is nothing to hold or the claim is refused.
pub(crate) fn claim<S: Store<Error: Debug>>(
    replica: &mut Replica<S>,
    on: &Branch,
    holds: Vec<DotRange>,
) -> Option<Dot> {
    if holds.is_empty() {
        return None;
    }
    match replica.claim(WRITER, 0, on, holds) {
        Ok(claim) => Some(claim.id),
        Err(MakeError::Held { .. } | MakeError::Unstarted) => None,
        Err(error) => unreachable!("the claim failed: {error:?}"),
    }
}

/// Releases every claim the writer holds on `replica`, as switching branch does first (agreed on Taiga #1014).
pub(crate) fn release_all<S: Store<Error: Debug>>(replica: &mut Replica<S>, holding: &mut Vec<Dot>) {
    for claim in holding.drain(..) {
        replica
            .release(WRITER, 0, claim)
            .expect("a peer releases only what it holds");
    }
}

pub(crate) fn lock_entries<S: Store>(replica: &Replica<S>) -> Vec<LockEntry> {
    replica.lock_entries().into_iter().cloned().collect()
}

/// Releases the oldest claim the writer holds on `replica`, if any.
pub(crate) fn release_oldest<S: Store<Error: Debug>>(replica: &mut Replica<S>, holding: &mut Vec<Dot>) {
    if !holding.is_empty() {
        let oldest = holding.remove(0);
        replica
            .release(WRITER, 0, oldest)
            .expect("a peer releases only what it holds");
    }
}

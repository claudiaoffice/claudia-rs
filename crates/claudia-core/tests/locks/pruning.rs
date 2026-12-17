//! Pruning the lock stream (D3032): a claim and its release go once every member acknowledged the release, unless
//! they made a step pending; what was pruned is never taken in again, and its ids and timestamps are never used again.

use claudia_core::replication::{Acknowledged, AllowAll, Branch, Replica, VersionVector};
use claudia_core::storage::Store;

use super::{ANA, CARL, HER, HIM, claim, hello_world, make, receive, receive_lock, release, stretch, text, typing};

/// Ana's claim and release of "lo wo", received by Ben.
fn released(
    ana: &mut Replica,
    ben: &mut Replica,
) -> (
    claudia_core::replication::LockEntry,
    claudia_core::replication::LockEntry,
) {
    let holds = stretch(ana, 3, 7);
    let hers = claim(ana, HER, holds);
    let released = release(ana, HER, hers.id);
    receive_lock(ben, &hers);
    receive_lock(ben, &released);
    (hers, released)
}

#[test]
fn a_release_every_member_acknowledged_is_pruned_with_its_claim_and_never_taken_in_again() {
    let (mut ana, mut ben, _) = hello_world();
    let (hers, gone) = released(&mut ana, &mut ben);
    let members = [ana.acknowledged(), ben.acknowledged()];
    assert_eq!(ana.prune_locks(&members), Ok(vec![hers.id]));
    assert_eq!(ben.prune_locks(&members), Ok(vec![hers.id]));
    assert_eq!(ana.lock_entries().len(), 0);
    let Ok(stored) = ana.store().locks();
    assert_eq!(stored, []);
    assert_eq!(receive_lock(&mut ana, &hers), [], "a pruned claim does not come back");
    assert_eq!(receive_lock(&mut ana, &gone), []);
    assert_eq!(ana.claims(&Branch::Main).len(), 0);
    let mut opened = Replica::open(ANA, ana.store().clone(), &AllowAll).expect("her store opens");
    assert_eq!(opened.acknowledged(), ana.acknowledged());
    let next = make(&mut opened, HER, typing(&ben, Some(0), "x"));
    assert!(
        next.lamport > gone.lamport,
        "no step is stamped at or before a pruned release"
    );
    let holds = stretch(&opened, 3, 7);
    let again = claim(&mut opened, HER, holds);
    assert_eq!(again.id.counter, gone.id.counter + 1, "a pruned id is never used again");
}

#[test]
fn a_claim_is_kept_until_every_member_acknowledged_its_release() {
    let (mut ana, mut ben, _) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let live = claim(&mut ana, HER, holds);
    receive_lock(&mut ben, &live);
    assert_eq!(
        ana.prune_locks(&[ana.acknowledged(), ben.acknowledged()]),
        Ok(vec![]),
        "not released"
    );
    let released = release(&mut ana, HER, live.id);
    assert_eq!(
        ana.prune_locks(&[ana.acknowledged(), ben.acknowledged()]),
        Ok(vec![]),
        "Ben has not the release"
    );
    receive_lock(&mut ben, &released);
    let primitives = typing(&ben, Some(10), "!");
    let ahead = make(&mut ben, HIM, primitives);
    assert_eq!(
        ana.prune_locks(&[ana.acknowledged(), ben.acknowledged()]),
        Ok(vec![]),
        "a step Ben has may yet come stamped before the release"
    );
    receive(&mut ana, &ahead);
    assert_eq!(
        ana.prune_locks(&[ana.acknowledged(), ben.acknowledged()]),
        Ok(vec![live.id])
    );
}

#[test]
fn a_claim_that_made_a_step_pending_is_kept_for_good() {
    let (mut ana, mut ben, _) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    let primitives = typing(&ben, Some(4), "X");
    let his = make(&mut ben, HIM, primitives);
    receive(&mut ana, &his);
    let released = release(&mut ana, HER, hers.id);
    receive_lock(&mut ben, &hers);
    receive_lock(&mut ben, &released);
    let members = [ana.acknowledged(), ben.acknowledged()];
    assert_eq!(ana.prune_locks(&members), Ok(vec![]));
    assert_eq!(ana.lock_entries().len(), 2);
    // A newcomer replaying the history and the claims kept orders his step as everyone does.
    let mut carl = crate::document::replica(CARL);
    for step in ana.history().steps().to_vec() {
        receive(&mut carl, &step);
    }
    for entry in ana.lock_entries().into_iter().cloned().collect::<Vec<_>>() {
        receive_lock(&mut carl, &entry);
    }
    assert_eq!(carl.main().pending(), ana.main().pending());
    assert_eq!(text(&carl), "helloX world");
}

#[test]
fn a_claim_that_beats_one_kept_is_kept() {
    let (mut ana, mut ben, _) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    let holds = stretch(&ben, 3, 7);
    let his = claim(&mut ben, HIM, holds);
    receive_lock(&mut ana, &his);
    receive_lock(&mut ben, &hers);
    let gone = release(&mut ana, HER, hers.id);
    receive_lock(&mut ben, &gone);
    let members = [ana.acknowledged(), ben.acknowledged()];
    assert_eq!(
        ana.prune_locks(&members),
        Ok(vec![]),
        "pruned, his claim would hold here and not elsewhere"
    );
    assert_eq!(ana.claims(&Branch::Main).len(), 0, "his claim lost for good");
    let without_locks = Acknowledged {
        steps: ana.acknowledged().steps,
        locks: VersionVector::default(),
    };
    assert_eq!(ana.prune_locks(&[without_locks]), Ok(vec![]));
}

#[test]
fn claims_of_different_ids_are_pruned_together() {
    let (mut ana, mut ben, _) = hello_world();
    let holds = stretch(&ana, 0, 1);
    let first = claim(&mut ana, HER, holds);
    let holds = stretch(&ana, 8, 9);
    let second = claim(&mut ana, HER, holds);
    for claim in [first.id, second.id] {
        release(&mut ana, HER, claim);
    }
    for entry in ana.lock_entries().into_iter().cloned().collect::<Vec<_>>() {
        receive_lock(&mut ben, &entry);
    }
    let members = [ana.acknowledged(), ben.acknowledged()];
    assert_eq!(ana.prune_locks(&members), Ok(vec![first.id, second.id]));
}

#[test]
fn a_claim_is_kept_until_every_lock_entry_a_member_acknowledged_is_here() {
    let (mut ana, mut ben, _) = hello_world();
    let holds = stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    let holds = stretch(&ben, 3, 7);
    let his = claim(&mut ben, HIM, holds);
    let gone = release(&mut ana, HER, hers.id);
    receive_lock(&mut ben, &hers);
    receive_lock(&mut ben, &gone);
    let members = [ana.acknowledged(), ben.acknowledged()];
    assert_eq!(
        ana.prune_locks(&members),
        Ok(vec![]),
        "Ben's claim, which hers beats, is not here yet"
    );
    receive_lock(&mut ana, &his);
    assert_eq!(ana.claims(&Branch::Main).len(), 0, "his claim lost, as on Ben's");
    assert_eq!(ben.claims(&Branch::Main).len(), 0);
}

#[test]
fn a_release_whose_claim_a_prune_cut_short_removed_is_not_kept() {
    let (mut ana, mut ben, _) = hello_world();
    let (_, gone) = released(&mut ana, &mut ben);
    let members = [ana.acknowledged(), ben.acknowledged()];
    assert_eq!(ana.prune_locks(&members).map(|pruned| pruned.len()), Ok(1));
    // The release's file is left, as a prune cut short after the claim's leaves it.
    let mut store = ana.store().clone();
    let Ok(()) = store.append_lock(claudia_core::storage::SealedLock::seal(&gone));
    let opened = Replica::open(ANA, store, &AllowAll).expect("her store opens");
    assert_eq!(
        opened.lock_entries().len(),
        0,
        "nobody is sent a release without its claim"
    );
    assert_eq!(opened.acknowledged(), ana.acknowledged());
}

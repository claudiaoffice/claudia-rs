//! Waiting steps and lock entries dropped by id (D3163): what one connection brought, dropped when its share of the
//! causal buffer is full or it closes, comes again through catch-up, as only what was delivered is in the version
//! vectors.

use claudia_core::replication::{AllowAll, Branch, DotRange, Replica};

use super::{ANA, AUTHOR, BEN, abc, document, dot, typing, words};

#[test]
fn a_waiting_step_dropped_by_id_is_gone_and_is_taken_in_when_it_comes_again() {
    let [a, b, c] = <[_; 3]>::try_from(abc()).unwrap();
    let mut ben = document::replica(BEN);
    assert_eq!(ben.receive(c.clone(), &AllowAll), Ok(vec![]));
    assert_eq!(ben.receive(b.clone(), &AllowAll), Ok(vec![]));
    assert!(ben.is_waiting(c.id));

    assert_eq!(ben.drop_waiting(&[c.id]), 1);

    assert!(!ben.is_waiting(c.id));
    assert!(ben.is_waiting(b.id), "only the step named is dropped");
    assert_eq!(ben.history().buffered(), 1);
    assert_eq!(ben.receive(a, &AllowAll), Ok(vec![dot(ANA, 1), dot(ANA, 2)]));
    assert_eq!(
        ben.receive(c, &AllowAll),
        Ok(vec![dot(ANA, 3)]),
        "not ignored as here already"
    );
    assert_eq!(words(&ben), "abc");
}

#[test]
fn a_step_delivered_or_never_here_is_not_dropped() {
    let [a, b, _] = <[_; 3]>::try_from(abc()).unwrap();
    let mut ben = document::replica(BEN);
    ben.receive(a.clone(), &AllowAll).unwrap();

    assert_eq!(ben.drop_waiting(&[a.id, b.id]), 0);

    assert!(!ben.is_waiting(a.id), "a step delivered does not wait");
    assert_eq!(words(&ben), "a");
}

#[test]
fn several_waiting_steps_are_dropped_at_once() {
    let [a, b, c] = <[_; 3]>::try_from(abc()).unwrap();
    let mut ben = document::replica(BEN);
    ben.receive(c.clone(), &AllowAll).unwrap();
    ben.receive(b.clone(), &AllowAll).unwrap();

    assert_eq!(ben.drop_waiting(&[b.id, c.id]), 2);

    assert_eq!(ben.history().buffered(), 0);
    assert_eq!(ben.receive(a, &AllowAll), Ok(vec![dot(ANA, 1)]));
}

#[test]
fn a_waiting_lock_entry_dropped_by_id_is_gone_and_is_taken_in_when_it_comes_again() {
    let mut ana = Replica::new(ANA);
    document::receive_document(&mut ana, &AllowAll);
    let typed = ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap().clone();
    let holds = vec![DotRange::of(dot(ANA, 1))];
    let claim = ana.claim(AUTHOR, 0, &Branch::Main, holds).unwrap().clone();
    let mut ben = document::replica(BEN);
    assert_eq!(
        ben.receive_lock(claim.clone(), &AllowAll),
        Ok(vec![]),
        "it waits for the step it follows"
    );
    assert!(ben.is_lock_waiting(claim.id));
    assert!(
        !ben.is_waiting(claim.id),
        "the step of the same dot does not wait: lock entries count apart"
    );

    assert_eq!(ben.drop_waiting_locks(&[claim.id]), 1);
    assert_eq!(ben.drop_waiting_locks(&[claim.id]), 0, "dropped once");

    assert_eq!(ben.locks_buffered(), 0);
    ben.receive(typed, &AllowAll).unwrap();
    assert!(
        ben.lock_entries().is_empty(),
        "the claim dropped is not delivered with its step"
    );
    assert_eq!(ben.receive_lock(claim.clone(), &AllowAll), Ok(vec![claim.id]));
}

#[test]
fn only_the_lock_entries_named_are_dropped() {
    let mut ana = Replica::new(ANA);
    document::receive_document(&mut ana, &AllowAll);
    ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap();
    let first = ana
        .claim(AUTHOR, 0, &Branch::Main, vec![DotRange::of(dot(ANA, 1))])
        .unwrap()
        .clone();
    let second = ana
        .claim(AUTHOR, 0, &Branch::Main, vec![DotRange::of(dot(ANA, 5))])
        .unwrap()
        .clone();
    let mut ben = document::replica(BEN);
    ben.receive_lock(second.clone(), &AllowAll).unwrap();
    ben.receive_lock(first.clone(), &AllowAll).unwrap();

    assert_eq!(ben.drop_waiting_locks(&[first.id]), 1);

    assert_eq!(ben.locks_buffered(), 1);
    assert!(!ben.is_lock_waiting(first.id));
    assert!(ben.is_lock_waiting(second.id));
}

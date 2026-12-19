//! The lock entries a command makes are handed out with its answer, as the store keeps them, in order (#1088): the
//! document host sends on only what the kernel hands out.

use claudia_core::replication::{LockEntry, LockKind, Replica, SessionChar};
use claudia_core::storage::Store;

use super::{command, kept, replace, two_paragraphs, typing};
use crate::common::HER;

/// The lock entries `replica`'s store keeps, in the order stored.
#[expect(
    clippy::expect_used,
    reason = "a test helper: the store keeps what the kernel sealed"
)]
fn stored(replica: &Replica) -> Vec<LockEntry> {
    let Ok(sealed) = replica.store().locks();
    sealed
        .iter()
        .map(|entry| entry.unseal().expect("the store keeps what it sealed"))
        .collect()
}

#[test]
fn a_command_that_ends_a_session_and_begins_another_hands_out_its_release_and_the_new_claim() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    let first = replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    assert!(first.began);
    assert_eq!(first.locks, stored(&ana), "the first claim");
    let claim = first.locks[0].id;
    let typed = replace(&mut typing, &mut ana, &command(HER, Some(kept(20)), None, "X"), 2).expect("nothing holds it");
    assert!(typed.began);
    let store = stored(&ana);
    assert_eq!(
        typed.locks,
        store[1..],
        "the release, then the new claim, as the store keeps them"
    );
    assert_eq!(typed.locks[0].kind, LockKind::Release { claim });
    assert!(matches!(typed.locks[1].kind, LockKind::Claim { .. }));
}

#[test]
fn a_keystroke_in_the_session_hands_out_no_lock_entry() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    let typed = replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(SessionChar::Local(1)), None, "?"),
        2,
    )
    .expect("the session holds it");
    assert!(!typed.began);
    assert_eq!(typed.locks, []);
}

#[test]
fn an_edit_of_a_break_hands_out_the_release_of_the_session_it_ended() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    let typed = replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(SessionChar::Local(1)), None, "¶"),
        2,
    )
    .expect("nothing holds it");
    assert!(!typed.began, "a step of its own begins no session");
    assert_eq!(typed.locks, stored(&ana)[1..]);
    let ended = typing
        .end_session(&mut ana, 3, &claudia_core::replication::AllowAll)
        .expect("nothing is live");
    assert_eq!((ended.ended, ended.locks), (None, Vec::new()));
}

#[test]
fn ending_a_session_hands_out_its_release() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    let ended = typing
        .end_session(&mut ana, 2, &claudia_core::replication::AllowAll)
        .expect("the store keeps it");
    assert!(ended.ended.is_some());
    assert_eq!(ended.locks, stored(&ana)[1..]);
}

//! Every lock entry a replica hands out was stored first (D3050), so that recovery (D3074) can release every claim a
//! crashed opening sent: a claim that reached another device but not its own store would hide the steps behind it on
//! every replica for good (Taiga #1088). Each path that makes a lock entry is tried with the store failing at each of
//! its writes, then the device crashes and the next opening recovers; `any_order.rs` tries them in any order.

#[path = "../document/mod.rs"]
mod document;
#[path = "../flaky/mod.rs"]
#[expect(
    dead_code,
    reason = "these tests read the store's lock entries, not its words or dots"
)]
mod flaky;

mod any_order;
mod device;

use claudia_core::replication::{Branch, LockKind};
use claudia_core::storage::Store;
use device::{Device, Peer};

/// What a device does in one scenario: the store fails at the write `failing` of it and every write after it; the
/// failing write is kept all the same if `lands`.
#[derive(Debug, Clone, Copy)]
struct Failure {
    failing: u32,
    lands: bool,
}

/// Ana types, begins a lock session, hands it over at the longest time, goes apart with a session live and begins one
/// while apart; her store fails as `failure` says. She hands out what she has to Ben after each of them, as her program would.
fn scenario(ana: &mut Device, ben: &mut Peer, failure: Option<Failure>) {
    if let Some(Failure { failing, lands }) = failure {
        ana.fail(failing, lands);
    }
    ana.type_text(0, "hello world");
    ben.take(ana);
    ana.begin(&Branch::Main, 0..5);
    ben.take(ana);
    ana.key("!");
    ben.take(ana);
    ana.hand_session_over(6..11);
    ben.take(ana);
    ana.key("?");
    ana.end();
    ben.take(ana);
    ana.begin(&Branch::Main, 0..5);
    ana.key("#");
    ana.go_apart();
    ben.take(ana);
    ana.begin_apart();
    ben.take(ana);
    ana.key("?");
    ana.end();
    ben.take(ana);
}

/// How many writes the scenario makes when the store works.
fn writes() -> u32 {
    let (mut ana, mut ben) = (Device::new(), Peer::new());
    ana.store().fail_after(u32::MAX);
    scenario(&mut ana, &mut ben, None);
    u32::MAX - ana.store().succeeding.get().unwrap_or(u32::MAX)
}

/// Must not break: E18.2. The key risk of recovery after a crash: a claim reaches another device but not its own store,
/// so that no later opening of that device releases it and the steps behind it stay hidden on every replica for good.
/// Ana's store fails at each write of every path that makes a lock entry, cleanly or keeping the write it reports
/// failed, and the device crashes; whatever Ben was handed is released once the next opening recovered.
#[test]
fn must_not_break_every_claim_handed_out_is_released_after_a_crash_at_any_write() {
    let writes = writes();
    assert!(
        writes > 10,
        "the scenario writes the steps, claims, releases and saved sessions"
    );
    for failing in 0..=writes {
        for lands in [false, true] {
            let (mut ana, mut ben) = (Device::new(), Peer::new());
            scenario(&mut ana, &mut ben, Some(Failure { failing, lands }));
            ana.crash_and_recover();
            ben.take(&ana);
            ana.assert_everything_handed_out_is_kept();
            ben.assert_every_claim_released();
            ana.assert_every_claim_released();
        }
    }
}

#[test]
fn a_claim_begun_with_a_session_is_handed_out_only_once_it_is_stored() {
    let mut ana = Device::new();
    ana.type_text(0, "hello");
    ana.store().fail_after(0);
    ana.begin(&Branch::Main, 0..3);
    assert!(
        ana.lock_entries().is_empty(),
        "nothing to send: the claim was not stored"
    );
    ana.store().work();
    ana.begin(&Branch::Main, 0..3);
    let entries = ana.lock_entries();
    let [claim] = entries.as_slice() else {
        panic!("one claim");
    };
    assert!(matches!(claim.kind, LockKind::Claim { .. }));
    ana.assert_everything_handed_out_is_kept();
}

#[test]
fn a_session_hand_over_claims_the_new_words_before_it_releases_the_old_and_stores_both_first() {
    let (mut ana, mut ben) = (Device::new(), Peer::new());
    ana.type_text(0, "hello world");
    ana.begin(&Branch::Main, 0..5);
    ana.key("!");
    let new = ana.hand_session_over(6..11).expect("the store works");
    ben.take(&ana);
    let kinds: Vec<_> = ana.lock_entries().iter().map(|entry| entry.kind.clone()).collect();
    let old = ana.lock_entries()[0].id;
    assert!(
        matches!(kinds.as_slice(), [LockKind::Claim { .. }, LockKind::Claim { .. }, LockKind::Release { claim }] if *claim == old),
        "the old claim, the new one, then the old one's release: {kinds:?}"
    );
    assert!(ana.lock_entries().iter().any(|entry| entry.id == new));
    ana.assert_everything_handed_out_is_kept();
    // A crash before the new session ends: its saved session survived the session hand-over (D3067), and the next opening
    // makes its result and releases its claim.
    ana.key("?");
    ana.crash_and_recover();
    ben.take(&ana);
    ben.assert_every_claim_released();
    assert!(ana.text().contains('?'), "what was typed in the new session is kept");
}

#[test]
fn a_session_live_when_the_device_goes_apart_is_released_on_main() {
    let (mut ana, mut ben) = (Device::new(), Peer::new());
    ana.type_text(0, "hello");
    ana.begin(&Branch::Main, 0..3);
    ana.key("!");
    ana.go_apart();
    ben.take(&ana);
    assert_eq!(ana.claims_holding(), 0);
    ben.assert_every_claim_released();
    assert!(
        !ana.text().contains('!'),
        "the result went onto the offline branch, not main"
    );
}

#[test]
fn a_session_while_apart_claims_nothing() {
    let mut ana = Device::new();
    ana.type_text(0, "hello");
    ana.begin_apart();
    assert!(
        ana.lock_entries().is_empty(),
        "no claim, so nothing a crash could leave held"
    );
    ana.key("!");
    ana.end();
    assert!(ana.lock_entries().is_empty(), "and no release");
}

#[test]
fn a_claim_whose_write_failed_is_not_handed_out_even_if_the_disk_kept_it() {
    let (mut ana, mut ben) = (Device::new(), Peer::new());
    ana.type_text(0, "hello");
    ana.fail(0, true);
    ana.begin(&Branch::Main, 0..3);
    assert!(
        ana.lock_entries().is_empty(),
        "the replica counts the claim as not made"
    );
    let Ok(kept) = ana.store().inner.locks();
    assert_eq!(kept.len(), 1, "the disk kept it");
    ben.take(&ana);
    ana.crash_and_recover();
    ben.take(&ana);
    assert_eq!(
        ana.lock_entries().len(),
        2,
        "the claim read back from the store, and its release"
    );
    ben.assert_every_claim_released();
}

#[test]
fn a_claim_whose_write_failed_stays_held_unless_its_opening_counts_as_not_closed_cleanly() {
    let mut ana = Device::new();
    ana.type_text(0, "hello");
    ana.fail(0, true);
    ana.begin(&Branch::Main, 0..3);
    assert_eq!(ana.claims_holding(), 0, "the opening that wrote it does not know it");
    ana.close_as_if_cleanly();
    assert_eq!(
        ana.claims_holding(),
        1,
        "read back by the next opening, and released by none: a store that failed is not closed cleanly"
    );
}

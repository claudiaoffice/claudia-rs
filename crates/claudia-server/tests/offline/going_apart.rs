//! When a device counts itself apart (the design skeleton's Q1, the owner, 2026-12-18): no link of the document caught
//! up for 1 s, once the document met another device here; and D3120's order as it goes apart, which survives a kill.

use std::collections::BTreeSet;

use claudia_server::host::WindowEvent;
use claudia_server::program::{ApartBranch, AuthorPlace, PlaceBranch};

use crate::pair::{Pair, Who};

const DOG: &str = "The quick brown fox jumps over the lazy dog";

fn connected(connected: bool, apart: bool) -> WindowEvent {
    WindowEvent::Connected { connected, apart }
}

/// A document that never met another device cannot be on one: typing on main there loses nothing, and its window shows
/// no "Not connected" bar (Q1).
#[test]
fn a_device_that_never_met_another_never_goes_apart() {
    let mut pair = Pair::new("never-met", &[DOG]);
    assert_eq!(pair.ana.take_told(), [connected(false, false)], "the welcome");
    assert!(!pair.ana.host().waits_to_go_apart());
    pair.grace_over(Who::Ana);
    assert_eq!(pair.ana.take_told(), []);
    assert_eq!(pair.ana.place(), AuthorPlace::default());
}

/// The first link that catches up makes the device connected, and the document met (Q1, D3164).
#[test]
fn a_link_caught_up_makes_the_device_connected_and_the_document_met() {
    let mut pair = Pair::new("first-link", &[DOG]);
    pair.ana.take_told();
    pair.link();
    assert_eq!(pair.ana.take_told(), [connected(true, false)]);
    assert!(pair.ana.met().has_met);
    assert!(!pair.ana.host().waits_to_go_apart());
}

/// Must not break: E18.9. The key risk of going apart: a device that typed on main while no other device could see it
/// would merge its typing with another's on main, the case the owner rejected (#1099). After the grace, it is apart.
#[test]
fn must_not_break_once_met_a_device_without_a_link_caught_up_goes_apart_after_the_grace() {
    let mut pair = Pair::new("apart", &[DOG]);
    pair.link();
    pair.ana.take_told();
    pair.unlink();
    // The link went: not connected, not apart yet, as a blip does not count.
    assert_eq!(pair.ana.take_told(), [connected(false, false)]);
    assert!(pair.ana.host().waits_to_go_apart());
    assert_eq!(pair.ana.place().apart, None);
    pair.grace_over(Who::Ana);
    assert_eq!(pair.ana.take_told(), [connected(false, true)]);
    assert!(!pair.ana.host().waits_to_go_apart(), "apart already");
    let Some(ApartBranch::FromMain {
        from, started: None, ..
    }) = pair.ana.place().apart
    else {
        panic!("apart from main, not started: {:?}", pair.ana.place());
    };
    assert!(!from.is_empty(), "main's heads");
    assert_eq!(pair.ana.place().branch, PlaceBranch::Main);
}

/// A link that is back before the grace is over keeps the device on main: the grace passes over it.
#[test]
fn a_link_back_within_the_grace_keeps_the_device_on_main() {
    let mut pair = Pair::met("blip", &[DOG]);
    pair.unlink();
    pair.link();
    pair.ana.take_told();
    pair.grace_over(Who::Ana);
    assert_eq!(pair.ana.take_told(), []);
    assert_eq!(pair.ana.place().apart, None);
}

/// What the device types while apart goes on its offline branch, which it stores as started once its first step is
/// made; main stays as it was for the other device.
#[test]
fn typing_while_apart_starts_the_offline_branch_and_the_place_keeps_it() {
    let mut pair = Pair::met("started", &[DOG]);
    pair.unlink();
    pair.grace_over(Who::Ana);
    pair.types_after(Who::Ana, "brown", " red");
    assert_eq!(pair.text(Who::Ana), "The quick brown red fox jumps over the lazy dog");
    let Some(ApartBranch::FromMain { started: Some(_), .. }) = pair.ana.place().apart else {
        panic!("started: {:?}", pair.ana.place());
    };
}

/// Must not break: E18.9. The key risk of a kill while apart: the restarted device, not knowing its offline branch,
/// would type on main, or on a second branch, beside the words the kill left (Taiga #1044's note on #1063).
#[test]
fn must_not_break_a_device_killed_while_apart_finds_its_offline_branch_again() {
    let mut pair = Pair::met("killed", &[DOG]);
    pair.unlink();
    pair.grace_over(Who::Ana);
    // A live session, saved, never ended: recovery makes its result, which starts the offline branch.
    pair.types_live(Who::Ana, "brown", " red");
    pair.kill_and_start_again(Who::Ana);
    assert_eq!(
        pair.ana.take_told().last(),
        Some(&connected(false, true)),
        "apart after the restart"
    );
    assert_eq!(pair.text(Who::Ana), "The quick brown red fox jumps over the lazy dog");
    let Some(ApartBranch::FromMain {
        started: Some(started), ..
    }) = pair.ana.place().apart
    else {
        panic!("found again: {:?}", pair.ana.place());
    };
    pair.types_after(Who::Ana, "lazy", " old");
    assert_eq!(
        pair.text(Who::Ana),
        "The quick brown red fox jumps over the lazy old dog"
    );
    let Some(ApartBranch::FromMain {
        started: Some(still), ..
    }) = pair.ana.place().apart
    else {
        panic!("{:?}", pair.ana.place());
    };
    assert_eq!(still, started, "one offline branch");
    assert_eq!(pair.text(Who::Ben), DOG, "main as it was");
}

/// A restarted device that met another counts itself apart once the grace is over with no link, as any other.
#[test]
fn a_device_started_again_without_a_link_goes_apart_after_the_grace() {
    let mut pair = Pair::met("restart", &[DOG]);
    pair.unlink();
    pair.kill_and_start_again(Who::Ana);
    assert!(pair.ana.host().waits_to_go_apart());
    pair.grace_over(Who::Ana);
    assert_eq!(pair.ana.take_told().last(), Some(&connected(false, true)));
    let heads: BTreeSet<_> = match pair.ana.place().apart {
        Some(ApartBranch::FromMain { from, .. }) => from,
        other => panic!("{other:?}"),
    };
    assert!(!heads.is_empty());
}

/// A place file this build cannot read is never written over: the document does not open, as for the folder's other
/// files, so that a kept branch or a device apart is not forgotten.
#[test]
fn a_place_file_that_cannot_be_read_keeps_the_document_closed() {
    let mut pair = Pair::met("unreadable", &[DOG]);
    pair.ana.write_place("format = 2\n");
    assert!(pair.try_start_again(Who::Ana).is_err());
    assert_eq!(pair.ana.place_text(), "format = 2\n", "left as it is");
}

/// A device that met another again while apart, but whose connection caught up without a first have, stays apart;
/// once a second connection decides, its windows are told that it is no longer apart.
#[test]
fn the_windows_are_told_when_the_device_is_no_longer_apart_on_a_second_connection() {
    let mut pair = Pair::met("second-connection", &[DOG]);
    pair.unlink();
    pair.grace_over(Who::Ana);
    pair.ana.take_told();
    pair.ana.caught_up_without_a_first_have();
    assert_eq!(pair.ana.take_told(), [connected(true, true)]);
    pair.link();
    assert_eq!(pair.ana.take_told().last(), Some(&connected(true, false)));
}

/// Killed while apart a second time: the offline branch found again is the new one, not the one of the first absence,
/// merged since, nor a step typed on main.
#[test]
fn a_device_killed_while_apart_again_finds_the_new_offline_branch() {
    let mut pair = Pair::met("killed-again", &[DOG]);
    pair.types_after(Who::Ana, "quick", " very");
    pair.unlink();
    pair.grace_over(Who::Ana);
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ana, "brown", " red");
    pair.link();
    pair.unlink();
    pair.grace_over(Who::Ana);
    pair.types_live(Who::Ana, "lazy", " old");
    pair.kill_and_start_again(Who::Ana);
    pair.types_after(Who::Ana, "jumps", " high");
    assert_eq!(
        pair.text(Who::Ana),
        "The quick very brown red fox jumps high over the lazy old dog"
    );
}

/// A connection that goes before it caught up changes nothing the windows show: the device was not connected by it.
#[test]
fn a_connection_gone_before_it_caught_up_tells_the_windows_nothing() {
    let mut pair = Pair::met("never-caught-up", &[DOG]);
    assert_eq!(pair.ana.attached_and_gone(), []);
}

/// Must not break: E18.9. The key risk of D3120's order: a device that went apart without storing it would forget its
/// branch at a kill. When the place cannot be stored, the document closes, as when its store fails, and nothing moves.
#[test]
fn must_not_break_a_place_that_cannot_be_stored_closes_the_document_before_going_apart() {
    let mut pair = Pair::met("blocked", &[DOG]);
    pair.unlink();
    pair.ana.block_place();
    pair.grace_over(Who::Ana);
    assert!(pair.ana.host().store_failed());
    assert!(!pair.ana.host().is_apart());
}

/// While apart, `branches` names the offline branch as the author's own once its first step is made.
#[test]
fn branches_name_the_offline_branch_while_apart() {
    let mut pair = Pair::met("branches-apart", &[DOG]);
    pair.unlink();
    pair.grace_over(Who::Ana);
    assert_eq!(pair.ana.host().branches().own, None, "not started");
    pair.types_after(Who::Ana, "brown", " red");
    let Some(ApartBranch::FromMain { started, .. }) = pair.ana.place().apart else {
        panic!("{:?}", pair.ana.place());
    };
    assert_eq!(pair.ana.host().branches().own, started);
}

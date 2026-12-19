//! Typing while the device is apart (D3120, "Apart"): the live session is moved onto the offline branch and ended
//! there, its claim released on main; later sessions are on the offline branch and claim nothing; coming back ends
//! the session on the offline branch and types on the branch given, with claims.

use claudia_core::replication::{AllowAll, Branch, LockKind, Replica, SessionChar};

use super::{command, kept, on_failing_store, replace, shown, typing};
use crate::common::HER;

/// What `branch` of `replica` shows, with `¶` written for a paragraph break.
fn shown_on(replica: &mut Replica<impl claudia_core::storage::Store>, branch: &Branch) -> String {
    replica
        .branch(branch)
        .content()
        .text(&crate::common::key())
        .map_or_default(|text| text.text().replace(claudia_core::replication::PARAGRAPH_BREAK, "¶"))
}

#[test]
fn going_apart_ends_the_live_session_on_the_offline_branch_and_releases_it_on_main() {
    let (mut ana, _) = on_failing_store();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    let offline = Branch::From(ana.main().heads().clone());
    let ending = typing
        .go_apart(&mut ana, offline, 2, &AllowAll)
        .expect("the store keeps it");
    let step = ending
        .ended
        .and_then(|ended| ended.step)
        .expect("the session changed something");
    assert!(matches!(ending.locks.as_slice(), [release] if matches!(release.kind, LockKind::Release { .. })));
    assert_eq!(shown(&ana), "¶hello world¶second line", "main keeps what it had");
    let started = Branch::Id(step.id);
    assert_eq!(typing.branch(), &started, "the result started the offline branch");
    let typed = replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(SessionChar::Dot(step.id)), None, "?"),
        3,
    )
    .expect("nothing holds it");
    assert!(typed.began);
    assert_eq!(typed.locks, [], "a session while apart claims nothing");
    typing.end_session(&mut ana, 4, &AllowAll).expect("the store keeps it");
    assert_eq!(
        shown_on(&mut ana, &started),
        "¶hello world!?¶second line",
        "both on one branch"
    );
    assert_eq!(typing.branch(), &started);
}

/// With no session live, the first step made while apart starts the offline branch, and every later one goes on it.
#[test]
fn the_first_step_made_while_apart_starts_the_offline_branch_and_the_next_follow_it() {
    let (mut ana, _) = on_failing_store();
    let mut typing = typing();
    let offline = Branch::From(ana.main().heads().clone());
    let ending = typing
        .go_apart(&mut ana, offline.clone(), 1, &AllowAll)
        .expect("nothing to store");
    assert_eq!((ending.ended, ending.locks), (None, Vec::new()));
    assert_eq!(typing.branch(), &offline);
    assert!(!typing.claims(), "apart, its sessions claim nothing");
    let enter = replace(&mut typing, &mut ana, &command(HER, Some(kept(6)), None, "¶"), 2).expect("nothing holds it");
    let step = enter.step.expect("a break is a step of its own");
    assert_eq!(typing.branch(), &Branch::Id(step.id));
    replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!"), 3).expect("nothing holds it");
    typing.end_session(&mut ana, 4, &AllowAll).expect("the store keeps it");
    assert_eq!(shown_on(&mut ana, &Branch::Id(step.id)), "¶hello¶ world!¶second line");
    assert_eq!(shown(&ana), "¶hello world¶second line", "main keeps what it had");
    assert!(ana.lock_entries().is_empty(), "nothing claimed while apart");
}

#[test]
fn coming_back_ends_the_offline_session_and_claims_again_on_the_branch_given() {
    let (mut ana, _) = on_failing_store();
    let mut typing = typing();
    let offline = Branch::From(ana.main().heads().clone());
    typing
        .go_apart(&mut ana, offline, 1, &AllowAll)
        .expect("nothing to store");
    replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!"), 2).expect("nothing holds it");
    let ending = typing
        .come_back(&mut ana, Branch::Main, 3, &AllowAll)
        .expect("the store keeps it");
    assert!(
        ending.ended.and_then(|ended| ended.step).is_some(),
        "the offline session ended"
    );
    assert_eq!(typing.branch(), &Branch::Main);
    assert!(typing.claims());
    let typed = replace(&mut typing, &mut ana, &command(HER, Some(kept(6)), None, "x"), 4).expect("nothing holds it");
    assert!(matches!(typed.locks.as_slice(), [claim] if matches!(claim.kind, LockKind::Claim { .. })));
}

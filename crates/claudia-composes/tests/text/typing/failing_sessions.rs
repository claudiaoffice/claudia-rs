//! A store that fails while a session is handed over, moved apart or undone in: nothing is lost, the lock entries made
//! are handed out, and an unfinished ending is finished first (D3050, D3076, D3077, D3125).

use claudia_composes::TypingFailure;
use claudia_core::replication::{AllowAll, Branch, LockKind, MakeError, Replica, SessionChar};

use super::failing::{failing, preview};
use super::failing_store::{Failed, Failing};
use super::{command, kept, typing};
use crate::common::HER;

/// Ana's "¶hello world¶second line" over a failing store, "!" typed after "world" in a live session.
#[expect(clippy::expect_used, reason = "a test helper: the store works")]
fn typed() -> (Replica<Failing>, claudia_composes::TextTyping) {
    let mut ana = failing();
    let mut typing = typing();
    typing
        .replace_text(&mut ana, &command(HER, Some(kept(12)), None, "!"), 1, &AllowAll)
        .expect("the store works");
    (ana, typing)
}

fn store_failed<T>(result: &Result<T, Box<claudia_composes::TypingError<Failed>>>) -> bool {
    matches!(result, Err(error) if error.why == TypingFailure::Make(MakeError::Store(Failed)))
}

#[test]
fn a_session_hand_over_whose_result_cannot_be_made_is_finished_as_an_ending_next() {
    let (mut ana, mut typing) = typed();
    ana.store().succeeding.set(Some(0));
    let failed = typing.hand_session_over(&mut ana, 10, &AllowAll);
    assert!(store_failed(&failed), "{failed:?}");
    assert_eq!(preview(&typing), None, "never typed into again");
    ana.store().succeeding.set(None);
    let finished = typing
        .hand_session_over(&mut ana, 11, &AllowAll)
        .expect("the store works");
    assert!(!finished.began, "the ending is finished, and no session begins");
    assert!(finished.ended.is_some());
}

/// The result is made, then the new claim cannot be stored: the old session ends as usual, the store working again.
#[test]
fn a_session_hand_over_whose_new_claim_cannot_be_stored_ends_the_old_session() {
    let (mut ana, mut typing) = typed();
    // The saved session naming the result, the result: then the new claim fails.
    ana.store().one_failure_after.set(Some(2));
    let failed = typing.hand_session_over(&mut ana, 10, &AllowAll);
    assert!(store_failed(&failed), "{failed:?}");
    let Err(error) = failed else {
        unreachable!();
    };
    assert!(error.ended.is_some(), "the old session ended");
    assert!(
        matches!(error.locks.as_slice(), [release] if matches!(release.kind, LockKind::Release { .. })),
        "its release: {:?}",
        error.locks
    );
    assert_eq!(preview(&typing), None);
    assert_eq!(
        ana.claims(&Branch::Main),
        Vec::<&claudia_core::replication::LockEntry>::new()
    );
}

/// The new session holds, then the old claim's release cannot be stored: the new session is live, and recovery
/// releases the old claim.
#[test]
fn a_session_hand_over_whose_old_release_cannot_be_stored_keeps_the_new_session() {
    let (mut ana, mut typing) = typed();
    // The saved session naming the result, the result, the new claim, the new saved session: then the release fails.
    ana.store().succeeding.set(Some(4));
    let failed = typing.hand_session_over(&mut ana, 10, &AllowAll);
    assert!(store_failed(&failed), "{failed:?}");
    let Err(error) = failed else {
        unreachable!();
    };
    assert!(error.ended.is_some());
    assert!(matches!(error.locks.as_slice(), [claim] if matches!(claim.kind, LockKind::Claim { .. })));
    assert_eq!(preview(&typing).as_deref(), Some("world!"), "the new session is live");
}

#[test]
fn going_apart_with_a_session_the_store_cannot_move_changes_nothing() {
    let (mut ana, mut typing) = typed();
    ana.store().succeeding.set(Some(0));
    let offline = Branch::From(ana.main().heads().clone());
    let failed = typing.go_apart(&mut ana, offline, 2, &AllowAll);
    assert!(store_failed(&failed), "{failed:?}");
    assert_eq!(typing.branch(), &Branch::Main, "still on main");
    assert_eq!(preview(&typing).as_deref(), Some("world!"), "the session as it was");
}

/// An ending that failed is finished on the branch it was on before the device's typing goes apart.
#[test]
fn going_apart_finishes_an_ending_that_failed_on_its_own_branch_first() {
    let (mut ana, mut typing) = typed();
    ana.store().succeeding.set(Some(0));
    assert!(store_failed(&typing.end_session(&mut ana, 2, &AllowAll)));
    ana.store().succeeding.set(None);
    let offline = Branch::From(ana.main().heads().clone());
    let ending = typing
        .go_apart(&mut ana, offline.clone(), 3, &AllowAll)
        .expect("the store works");
    let step = ending.ended.and_then(|ended| ended.step).expect("the result is made");
    assert!(ana.main().heads().contains(&step.id), "on main, where it was");
    assert_eq!(typing.branch(), &offline, "nothing is made on the offline branch yet");
}

#[test]
fn an_undo_the_store_cannot_save_leaves_the_session_as_it_was() {
    let (mut ana, mut typing) = typed();
    ana.store().succeeding.set(Some(0));
    let failed = typing.undo(&mut ana, 2, &AllowAll);
    assert!(store_failed(&failed), "{failed:?}");
    assert_eq!(preview(&typing).as_deref(), Some("world!"));
}

#[test]
fn a_local_number_of_the_live_session_touches_it() {
    let (mut ana, typing) = typed();
    let local = SessionChar::Local(1);
    assert!(typing.touches_live_session(&mut ana, &command(HER, Some(local), None, "x")));
    assert!(typing.touches_live_session(&mut ana, &command(HER, Some(kept(4)), Some((kept(5), local)), "")));
}

#[test]
fn ctrl_z_without_a_live_session_ends_nothing() {
    let mut ana = failing();
    let ended = typing().undo(&mut ana, 1, &AllowAll).expect("nothing to store");
    assert_eq!(
        ended.map(|ending| (ending.ended, ending.locks)),
        Some((None, Vec::new()))
    );
}

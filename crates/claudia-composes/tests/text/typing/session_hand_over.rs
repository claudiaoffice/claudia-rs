//! The session hand-over at the longest time (D3120): the session's result, then the new claim on the same words around the
//! caret, then the old release, so that others see no gap; the window types on into the new session.

use claudia_core::replication::{AllowAll, Branch, DotRange, LockKind, SessionChar};

use super::{command, kept, on_failing_store, replace, shown, typing};
use crate::common::{HER, HIM};

#[test]
fn a_session_hand_over_ends_the_session_and_types_on_in_a_new_one_on_the_same_words() {
    let (mut ana, _) = on_failing_store();
    let mut typing = typing();
    let first = replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    let old = first.locks[0].id;
    let handed = typing
        .hand_session_over(&mut ana, 10, &AllowAll)
        .expect("the store keeps it");
    let ended = handed.ended.expect("the old session ended");
    let step = ended.step.expect("it changed something");
    assert_eq!(ended.names, [(1, step.id)]);
    assert_eq!(shown(&ana), "¶hello world!¶second line");
    assert!(handed.began);
    assert_eq!(
        handed.caret,
        Some(SessionChar::Dot(step.id)),
        "the caret stays after the \"!\""
    );
    let [claim, release] = handed.locks.as_slice() else {
        panic!("the new claim, then the old release: {:?}", handed.locks);
    };
    assert!(matches!(claim.kind, LockKind::Claim { .. }));
    assert_eq!(release.kind, LockKind::Release { claim: old });
    let live = typing.live().expect("the new session is live");
    assert_eq!(live.claim(), Some(claim.id));
    assert_eq!(live.preview(), "world!", "the same word around the caret");
    let typed = replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(SessionChar::Dot(step.id)), None, "?"),
        11,
    )
    .expect("the new session holds it");
    assert!(!typed.began, "typed into the new session");
}

/// The new claim is refused, as another device's claim won over the old one meanwhile: the old session ends as
/// usual, its result made once and its claim released, and no session is live.
#[test]
fn a_session_hand_over_whose_new_claim_is_refused_ends_the_session() {
    let (mut ana, mut ben) = on_failing_store();
    // A claim and a release of Ana's that Ben never sees: her next claim's stamp is larger than his, and loses.
    let Ok(raised) = ana.claim(
        HER,
        0,
        &Branch::Main,
        vec![DotRange::of(crate::common::dot(crate::common::ANA, 20))],
    ) else {
        panic!("nothing holds it");
    };
    let raised = raised.id;
    let Ok(_) = ana.release(HER, 0, raised) else {
        panic!("the claim is held");
    };
    let (mut hers, mut his) = (typing(), typing());
    replace(&mut hers, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    replace(&mut his, &mut ben, &command(HIM, Some(kept(12)), None, "?"), 1).expect("nothing holds it");
    for entry in ben.lock_entries().into_iter().cloned().collect::<Vec<_>>() {
        let _taken_or_failed = ana.receive_lock(entry, &AllowAll);
    }
    assert!(hers.claim_lost(&ana), "Ben's claim won");
    let steps = ana.history().steps().len();
    let handed = hers
        .hand_session_over(&mut ana, 10, &AllowAll)
        .expect("the store keeps it");
    assert!(!handed.began);
    assert!(
        handed.ended.and_then(|ended| ended.step).is_some(),
        "the result is made"
    );
    assert_eq!(ana.history().steps().len(), steps + 1, "once");
    let [release] = handed.locks.as_slice() else {
        panic!("the old release only: {:?}", handed.locks);
    };
    assert!(matches!(release.kind, LockKind::Release { .. }));
    assert!(hers.live().is_none());
    assert!(his.live().is_some());
}

#[test]
fn a_session_hand_over_without_a_live_session_makes_nothing() {
    let (mut ana, _) = on_failing_store();
    let handed = typing()
        .hand_session_over(&mut ana, 10, &AllowAll)
        .expect("nothing to store");
    assert_eq!((handed.ended, handed.began, handed.locks), (None, false, Vec::new()));
}

/// The caret inside the words held, not at their end: the new session's caret is where the old one's was.
#[test]
fn a_session_hand_over_keeps_a_caret_inside_the_words_it_holds() {
    let (mut ana, _) = on_failing_store();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, Some(kept(6)), None, "x"), 1).expect("nothing holds it");
    let handed = typing
        .hand_session_over(&mut ana, 10, &AllowAll)
        .expect("the store keeps it");
    let step = handed.ended.and_then(|ended| ended.step).expect("it changed something");
    assert_eq!(
        handed.caret,
        Some(SessionChar::Dot(step.id)),
        "after the \"x\", before \" world\""
    );
    assert_eq!(
        typing
            .live()
            .map(claudia_core::replication::Session::preview)
            .as_deref(),
        Some("hellox world")
    );
}

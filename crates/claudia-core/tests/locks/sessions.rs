//! Lock sessions (D3028; P2P design, decision 26): typing in the locked text, others seeing a preview, the
//! result as a few inserts and at most one delete, undo inside a session, and a saved session recovered after a crash.

use claudia_core::replication::{
    AllowAll, Branch, DotRange, LockKind, MakeError, Pending, Primitive, Recovered, Replica, Session, Step,
};
use claudia_core::storage::Store;

use super::{ANA, HER, HIM, REOPENED, at, body, claim, hello_world, receive, receive_lock, text};

/// Ana's session on "lo w" of "hello world", her cursor after "lo".
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn session(ana: &mut Replica) -> Session {
    ana.begin_session(HER, 0, &Branch::Main, body(), 3..7, 2)
        .expect("nothing else holds it")
}

fn end(ana: &mut Replica, session: &mut Session) -> Option<Step<claudia_core::replication::Primitives>> {
    let ended = ana.end_session(session, 10, &AllowAll);
    ended.ok().flatten().and_then(|ended| ended.step)
}

#[test]
fn typing_and_deleting_in_a_session_leaves_only_the_result() {
    let (mut ana, mut ben, _) = hello_world();
    let mut session = session(&mut ana);
    assert_eq!(session.preview(), "lo w");
    session.type_text(",teh", 1);
    assert!(session.backspace(1));
    assert!(session.backspace(1));
    session.type_text("he", 1);
    assert_eq!(session.preview(), "lo,the w", "what the others see");
    assert_eq!(text(&ana), "hello world", "nothing is in the history yet");
    let step = end(&mut ana, &mut session).expect("the session changed something");
    assert_eq!(
        step.payload.0,
        [Primitive::Insert {
            sequence: body(),
            after: Some(at(&ana, 4)),
            text: ",the".to_owned(),
        }],
        "the characters typed and deleted again never got ids"
    );
    receive(&mut ben, &step);
    assert_eq!(text(&ana), "hello,the world");
    assert_eq!(text(&ben), text(&ana));
}

#[test]
fn removing_old_characters_leaves_one_delete_and_the_edge_stays() {
    let (mut ana, _, typed) = hello_world();
    let mut session = session(&mut ana);
    assert!(session.backspace(1));
    assert!(session.backspace(1));
    assert!(
        !session.backspace(1),
        "the character before the stretch is not the session's"
    );
    session.move_to(9);
    assert_eq!(session.cursor(), 2, "at most at the end");
    session.move_to(0);
    assert!(session.delete_forward(1));
    assert!(session.delete_forward(1));
    assert!(!session.delete_forward(1));
    session.type_text("ab", 2);
    let step = end(&mut ana, &mut session).expect("the session changed something");
    let first = typed.id.counter;
    assert_eq!(
        step.payload.0,
        [
            Primitive::Insert {
                sequence: body(),
                after: Some(claudia_core::replication::Dot {
                    opening: ANA,
                    counter: first + 6
                }),
                text: "ab".to_owned(),
            },
            Primitive::Delete {
                sequence: body(),
                ranges: vec![DotRange {
                    opening: ANA,
                    first: first + 3,
                    last: first + 6,
                }],
            },
        ]
    );
    assert_eq!(text(&ana), "helaborld");
}

#[test]
fn a_session_holds_its_stretch_and_releases_after_its_result() {
    let (mut ana, mut ben, _) = hello_world();
    let mut session = session(&mut ana);
    let claim = session.claim().expect("a session on main claims");
    for entry in ana.lock_entries().into_iter().cloned().collect::<Vec<_>>() {
        receive_lock(&mut ben, &entry);
    }
    let inside = claudia_core::replication::Primitives(vec![Primitive::Insert {
        sequence: body(),
        after: Some(at(&ben, 2)),
        text: "X".to_owned(),
    }]);
    assert_eq!(
        ben.make(HIM, 0, inside, &AllowAll).map(|_| ()),
        Err(MakeError::Held { claim }),
        "the character before counts"
    );
    let before = claudia_core::replication::Primitives(vec![Primitive::Insert {
        sequence: body(),
        after: Some(at(&ben, 1)),
        text: "Y".to_owned(),
    }]);
    assert!(
        ben.make(HIM, 0, before, &AllowAll).is_ok(),
        "what comes before the stretch is free"
    );
    session.type_text("!", 1);
    let step = end(&mut ana, &mut session).expect("the session changed something");
    let release = ana
        .lock_entries()
        .into_iter()
        .find(|entry| entry.kind == LockKind::Release { claim })
        .cloned();
    assert_eq!(release.map(|release| release.parents), Some(vec![step.last()]));
    assert_eq!(ana.claims(&Branch::Main).len(), 0);
    let Ok(saved) = ana.store().session();
    assert_eq!(saved, None, "the saved session is forgotten");
}

#[test]
fn undo_in_a_session_takes_a_word_or_a_pause_at_a_time_and_a_keystroke_clears_redo() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    session.type_text("ab", 1);
    session.type_text(" cd", 1);
    session.type_text("e", 9);
    assert_eq!(session.preview(), "loab cde w");
    assert!(session.undo(), "what was typed after a pause");
    assert_eq!(session.preview(), "loab cd w");
    assert!(session.undo(), "a word");
    assert_eq!(session.preview(), "loab w");
    assert!(session.redo());
    assert_eq!(session.preview(), "loab cd w");
    assert!(session.backspace(10));
    assert!(!session.redo(), "a keystroke clears redo");
    for _ in 0..3 {
        assert!(session.undo());
    }
    assert_eq!(session.preview(), "lo w");
    assert!(!session.undo(), "nothing left in the session");
}

#[test]
fn ctrl_z_with_nothing_left_in_the_session_ends_it_and_the_session_is_one_undo_unit() {
    let (mut ana, _, _) = hello_world();
    let mut first = session(&mut ana);
    first.type_text("ab", 1);
    first.type_text(" cd", 1);
    end(&mut ana, &mut first);
    assert_eq!(text(&ana), "helloab cd world");
    let mut second = session(&mut ana);
    // Ctrl-Z: nothing to undo in the session, so it ends, leaving nothing, and the history's undo goes on.
    assert!(!second.undo());
    assert_eq!(end(&mut ana, &mut second), None);
    second.move_to(0);
    assert!(ana.undo(HER, 11, &Branch::Main, &AllowAll).is_ok());
    assert_eq!(text(&ana), "hello world", "the whole first session is one unit");
}

#[test]
fn a_session_is_over_after_its_idle_time_or_its_longest_time() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    assert!(!session.is_over(4, 5, 60));
    assert!(session.is_over(5, 5, 60));
    session.type_text("a", 50);
    assert!(!session.is_over(54, 5, 60));
    assert!(session.is_over(60, 5, 60));
}

#[test]
fn a_session_left_by_a_crash_is_recovered_onto_its_branch_in_the_next_opening() {
    let (mut ana, mut ben, _) = hello_world();
    let mut session = session(&mut ana);
    let held = session.claim().expect("a session on main claims");
    receive_lock(&mut ben, &ana.lock_entries()[0].clone());
    session.type_text("!", 1);
    ana.save_session(&session).expect("the store keeps it");
    let mut opened = Replica::open(REOPENED, ana.store().clone(), &AllowAll).expect("her store opens");
    assert_eq!(
        opened.claims(&Branch::Main).len(),
        1,
        "the claim was kept before it was sent"
    );
    let typing = super::typing(&opened, Some(4), "?");
    assert!(
        matches!(opened.make(HER, 20, typing, &AllowAll), Err(MakeError::Held { claim }) if claim == held),
        "the claim of the crashed opening holds her new typing until it is recovered"
    );
    let recovered = opened
        .recover(&[ANA], 20, &AllowAll)
        .expect("the saved session is whole");
    let step = recovered.step.expect("the session changed something");
    assert_eq!(step.id.opening, REOPENED, "made in the opening that recovers");
    assert_eq!(text(&opened), "hello! world");
    assert_eq!(opened.claims(&Branch::Main).len(), 0);
    let [release] = recovered.releases.as_slice() else {
        panic!("one release: the session's claim");
    };
    assert_eq!(release.kind, LockKind::Release { claim: held });
    assert_eq!(release.id.opening, REOPENED);
    receive(&mut ben, &step);
    assert_eq!(
        ben.main().pending(),
        [(step.id, Pending::Hidden { claim: held })].into(),
        "the result is another opening's step behind the claim until its release"
    );
    receive_lock(&mut ben, release);
    assert_eq!(text(&ben), "hello! world");
    assert_eq!(
        opened.stacks(&Branch::Main, HER, REOPENED).undo,
        [step.id],
        "she can undo the recovered typing, and nothing from before the crash"
    );
    let again = opened.recover(&[ANA], 21, &AllowAll).expect("the store works");
    assert_eq!(again, Recovered::default(), "nothing is left to recover");
}

#[test]
fn recovering_leaves_one_claim_kept_for_good_per_crash() {
    let (mut ana, mut ben, _) = hello_world();
    let mut session = session(&mut ana);
    let held = session.claim().expect("a session on main claims");
    receive_lock(&mut ben, &ana.lock_entries()[0].clone());
    session.type_text("!", 1);
    ana.save_session(&session).expect("the store keeps it");
    let mut opened = Replica::open(REOPENED, ana.store().clone(), &AllowAll).expect("her store opens");
    let recovered = opened
        .recover(&[ANA], 20, &AllowAll)
        .expect("the saved session is whole");
    receive(&mut ben, &recovered.step.expect("the session changed something"));
    for release in &recovered.releases {
        receive_lock(&mut ben, release);
    }
    let members = [opened.acknowledged(), ben.acknowledged()];
    assert_eq!(
        opened.prune_locks(&members),
        Ok(vec![]),
        "the claim made the recovered result pending (D3032)"
    );
    assert_eq!(ben.prune_locks(&members), Ok(vec![]));
    assert!(opened.lock_entries().iter().any(|entry| entry.id == held));
}

#[test]
fn a_session_on_a_branch_not_started_yet_claims_nothing_and_its_result_starts_the_branch() {
    let (mut ana, _, typed) = hello_world();
    let restored = Branch::From([typed.last()].into());
    let mut session = ana
        .begin_session(HER, 0, &restored, body(), 3..7, 2)
        .expect("nobody else is there");
    assert_eq!(session.claim(), None);
    assert_eq!(ana.lock_entries().len(), 0);
    session.type_text("!", 1);
    let step = end(&mut ana, &mut session).expect("the session changed something");
    assert_eq!(step.branch, step.id);
    assert_eq!(text(&ana), "hello world", "main is untouched");
}

#[test]
fn a_session_whose_claim_lost_still_leaves_its_result_pending() {
    let (mut ana, mut ben, _) = hello_world();
    let holds = super::stretch(&ana, 3, 7);
    let hers = claim(&mut ana, HER, holds);
    let mut his = ben
        .begin_session(HIM, 0, &Branch::Main, body(), 3..7, 2)
        .expect("he knows no claim");
    receive_lock(&mut ben, &hers);
    his.type_text("X", 1);
    let ended = ben.end_session(&mut his, 2, &AllowAll);
    let step = ended
        .ok()
        .flatten()
        .and_then(|ended| ended.step)
        .expect("his typing is never lost");
    assert_eq!(
        ben.main().pending(),
        [(step.id, Pending::Hidden { claim: hers.id })].into()
    );
    assert_eq!(text(&ben), "hello world");
}

#[test]
fn a_session_holds_the_deleted_characters_inside_its_stretch() {
    let (mut ana, mut ben, _) = hello_world();
    let o = at(&ana, 4);
    let deleting = claudia_core::replication::Primitives(vec![Primitive::Delete {
        sequence: body(),
        ranges: vec![DotRange::of(o)],
    }]);
    ana.make(HER, 0, deleting, &AllowAll).expect("nothing holds it");
    assert_eq!(text(&ana), "hell world");
    let session = ana
        .begin_session(HER, 0, &Branch::Main, body(), 3..6, 0)
        .expect("nothing holds it");
    // Ben has not seen the delete, and types after the "o" he still sees.
    let typed = claudia_core::replication::Primitives(vec![Primitive::Insert {
        sequence: body(),
        after: Some(o),
        text: "X".to_owned(),
    }]);
    let his = ben.make(HIM, 0, typed, &AllowAll).expect("he knows no claim").clone();
    receive(&mut ana, &his);
    let claim = session.claim().expect("a session on main claims");
    assert_eq!(ana.main().pending(), [(his.id, Pending::Hidden { claim })].into());
    assert_eq!(text(&ana), "hell world");
}

#[test]
fn keystrokes_a_pause_apart_are_two_units_and_removed_characters_apart_two_ranges() {
    let (mut ana, _, typed) = hello_world();
    let mut session = session(&mut ana);
    session.type_text("a", 1);
    session.type_text("b", 3);
    assert!(session.undo());
    assert_eq!(session.preview(), "loa w", "two seconds is a pause");
    assert!(session.undo());
    session.move_to(4);
    assert!(session.backspace(5));
    session.move_to(1);
    assert!(session.backspace(6));
    let step = end(&mut ana, &mut session).expect("the session changed something");
    let one = |counter| DotRange {
        opening: ANA,
        first: typed.id.counter + counter,
        last: typed.id.counter + counter,
    };
    assert_eq!(
        step.payload.0,
        [Primitive::Delete {
            sequence: body(),
            ranges: vec![one(3), one(6)],
        }]
    );
}

#[test]
fn a_session_on_a_stretch_past_the_end_of_the_text_holds_what_there_is() {
    let (mut ana, mut ben, _) = hello_world();
    let session = ana
        .begin_session(HER, 0, &Branch::Main, body(), 6..40, 0)
        .expect("nothing else holds it");
    assert_eq!(session.preview(), "world");
    let claimed = ana.lock_entries()[0].clone();
    assert_eq!(claimed.holds(), super::stretch(&ana, 5, 10).as_slice());
    receive_lock(&mut ben, &claimed);
    let primitives = super::typing(&ben, Some(10), "!");
    assert!(matches!(
        ben.make(HIM, 0, primitives, &AllowAll),
        Err(MakeError::Held { .. })
    ));
}

#[test]
fn recovering_releases_the_claims_of_the_openings_named_and_no_others() {
    let (mut ana, mut ben, _) = hello_world();
    let holds = super::stretch(&ben, 0, 1);
    let his = claim(&mut ben, HIM, holds);
    receive_lock(&mut ana, &his);
    let holds = super::stretch(&ana, 6, 9);
    let hers = claim(&mut ana, HER, holds);
    let Ok(nothing) = ana.recover(&[], 5, &AllowAll) else {
        panic!("the store works");
    };
    assert_eq!(nothing, Recovered::default(), "no opening named, nothing released");
    let Ok(recovered) = ana.recover(&[ANA], 5, &AllowAll) else {
        panic!("the store works");
    };
    assert_eq!(recovered.step, None, "no saved session to recover");
    let released: Vec<_> = recovered.releases.iter().map(|entry| entry.kind.clone()).collect();
    assert_eq!(released, [LockKind::Release { claim: hers.id }]);
    let holding: Vec<_> = ana.claims(&Branch::Main).iter().map(|claim| claim.id).collect();
    assert_eq!(holding, [his.id], "her claim no session ends is released, his stays");
}

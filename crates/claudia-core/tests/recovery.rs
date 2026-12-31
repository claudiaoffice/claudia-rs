//! Recovering from crashes (D3028, D3074): a saved session ended again after its store failed makes its result once,
//! and a later opening ends it and releases the claims of the openings that crashed.

#[expect(
    dead_code,
    reason = "these tests start from a store that fails when told to (`flaky::flaky`), never from `document::replica`"
)]
mod document;
mod flaky;

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, DotRange, EndError, MakeError, OpeningId, RecoverError, Replica,
};
use claudia_core::storage::{MemoryStore, SESSION_FORMAT, Store, UnsealError};
use flaky::{Failed, Flaky, dot, flaky, text, typing, words};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
/// Ana's replica opened again after a crash, and again after a second one: each opening has an id of its own (D3074).
const SECOND: OpeningId = OpeningId::from_random(0xa12a);
const THIRD: OpeningId = OpeningId::from_random(0xa13a);
const AUTHOR: AuthorId = AuthorId(7);

/// The replica in `store` opened again as `opening`, after a crash, over a store that fails when told to.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a store that does not open is the failure wanted"
)]
fn reopened(opening: OpeningId, store: &Flaky) -> Replica<Flaky> {
    let store = Flaky {
        inner: store.inner.clone(),
        ..Flaky::default()
    };
    Replica::open(opening, store, &AllowAll).unwrap()
}

#[test]
fn a_session_ended_again_after_its_store_failed_leaves_its_result_once() {
    let mut ana = flaky(ANA);
    ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap();
    let mut session = ana.begin_session(AUTHOR, 0, &Branch::Main, text(), 1..4, 3).unwrap();
    session.type_text("!", 1);
    // The saved session naming the result and the result are kept; the release is not.
    ana.store().fail_after(2);
    assert_eq!(
        ana.end_session(&mut session, 2, &AllowAll),
        Err(EndError::Store(Failed))
    );
    assert_eq!(words(&ana), "hell!o");
    assert_eq!(ana.claims(&Branch::Main).len(), 1);
    ana.store().work();
    let mut opened = Replica::open(SECOND, ana.store().inner.clone(), &AllowAll).unwrap();
    let recovered = opened.recover(&[ANA], 3, &AllowAll).unwrap();
    assert_eq!(
        recovered.step.map(|step| step.id),
        Some(dot(ANA, 6)),
        "the result made in the opening before"
    );
    assert_eq!(words(&opened), "hell!o", "made once");
    assert_eq!(opened.claims(&Branch::Main).len(), 0);
    assert!(
        ana.end_session(&mut session, 4, &AllowAll)
            .unwrap()
            .unwrap()
            .step
            .is_some()
    );
    assert_eq!(words(&ana), "hell!o");
}

/// An ending that failed after it made the result tells which step that is, to be sent on before the session ends.
#[test]
fn the_result_an_ending_made_before_it_failed_is_named() {
    let mut ana = flaky(ANA);
    ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap();
    let mut session = ana.begin_session(AUTHOR, 0, &Branch::Main, text(), 1..4, 3).unwrap();
    session.type_text("!", 1);
    assert_eq!(ana.made_result(&session), None, "not made yet");
    // The saved session naming the result fails: nothing is made.
    ana.store().fail_after(0);
    assert_eq!(
        ana.end_session(&mut session, 2, &AllowAll),
        Err(EndError::Store(Failed))
    );
    assert_eq!(ana.made_result(&session), None);
    // The saved session and the result are kept; the release is not.
    ana.store().fail_after(2);
    assert_eq!(
        ana.end_session(&mut session, 3, &AllowAll),
        Err(EndError::Store(Failed))
    );
    assert_eq!(ana.made_result(&session).map(|step| step.id), Some(dot(ANA, 6)));
}

#[test]
fn a_saved_session_that_cannot_be_unsealed_is_named_and_kept() {
    let mut store = MemoryStore::default();
    let Ok(()) = store.save_session(&[9, 9]);
    let mut ana = Replica::open(ANA, store, &AllowAll).unwrap();
    let error = ana.recover(&[], 0, &AllowAll).unwrap_err();
    assert_eq!(error, RecoverError::Unseal(UnsealError::NewerFormat { found: 9 }));
    assert_eq!(
        error.to_string(),
        format!("the saved session is in format 9, newer than format {SESSION_FORMAT} that this version reads")
    );
    assert_eq!(ana.store().session(), Ok(Some(vec![9, 9])));
}

/// D3126: a saved session has a format of its own, so one an older version saved, before its new characters had local
/// numbers (format 1) or before its undo units were changes (format 2, D3079), is told apart from a newer one and from
/// bytes that are no session.
#[test]
fn a_saved_session_of_an_older_format_is_named_as_older_and_kept() {
    for found in [1, 2] {
        let mut store = MemoryStore::default();
        let Ok(()) = store.save_session(&[found, 0]);
        let mut ana = Replica::open(ANA, store, &AllowAll).unwrap();
        let error = ana.recover(&[], 0, &AllowAll).unwrap_err();
        assert_eq!(error, RecoverError::Unseal(UnsealError::OlderFormat { found }));
        assert_eq!(
            error.to_string(),
            format!(
                "the saved session is in format {found}, older than format {SESSION_FORMAT} that this version reads"
            )
        );
        assert_eq!(ana.store().session(), Ok(Some(vec![found, 0])));
    }
    assert_eq!(
        UnsealError::OlderFormat { found: 1 }.to_string(),
        "the bytes are in format 1, which this version no longer reads"
    );
}

#[test]
fn a_saved_session_starts_with_the_format_of_saved_sessions() {
    let mut ana = flaky(ANA);
    ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap();
    ana.begin_session(AUTHOR, 0, &Branch::Main, text(), 1..4, 3).unwrap();
    let saved = ana.store().session().unwrap().unwrap();
    assert_eq!(saved.first(), Some(&SESSION_FORMAT));
    assert_ne!(SESSION_FORMAT, claudia_core::storage::STEP_FORMAT);
}

#[test]
fn a_session_that_cannot_be_saved_leaves_no_claim() {
    let mut ana = flaky(ANA);
    ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap();
    ana.store().fail_after(1);
    let failure = ana.begin_session(AUTHOR, 0, &Branch::Main, text(), 1..4, 3).map(|_| ());
    assert_eq!(failure, Err(MakeError::Store(Failed)));
    ana.store().work();
    let recovered = ana.recover(&[ANA], 1, &AllowAll).unwrap();
    assert_eq!(recovered.step, None);
    assert_eq!(recovered.releases.len(), 1, "the claim made before the saving failed");
    assert_eq!(
        ana.claims(&Branch::Main).len(),
        0,
        "nobody is held by a session that did not begin"
    );
}

#[test]
fn a_session_ended_again_after_its_result_failed_does_not_take_another_step_as_its_result() {
    let mut ana = flaky(ANA);
    let typed = ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap().clone();
    let mut session = ana.begin_session(AUTHOR, 0, &Branch::Main, text(), 1..4, 3).unwrap();
    session.type_text("!", 1);
    // The saved session naming the result is kept; the result is not.
    ana.store().fail_after(1);
    assert_eq!(
        ana.end_session(&mut session, 2, &AllowAll),
        Err(EndError::Store(Failed))
    );
    ana.store().work();
    ana.make(AUTHOR, 2, typing(Some(typed.last()), "?"), &AllowAll).unwrap();
    let result = ana
        .end_session(&mut session, 3, &AllowAll)
        .unwrap()
        .unwrap()
        .step
        .unwrap();
    assert_eq!(result.payload, session.result());
    assert_eq!(words(&ana), "hell!o?");
}

/// Else the others would wait for a claim that nobody ends any more.
#[test]
fn a_session_whose_release_alone_was_not_stored_has_not_ended() {
    let mut ana = flaky(ANA);
    ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap();
    let mut session = ana.begin_session(AUTHOR, 0, &Branch::Main, text(), 1..4, 3).unwrap();
    session.type_text("!", 1);
    // The saved session naming the result and the result are kept; the release is not, and the store works again.
    ana.store().once.set(true);
    ana.store().fail_after(2);
    assert_eq!(
        ana.end_session(&mut session, 2, &AllowAll),
        Err(EndError::Store(Failed))
    );
    assert!(ana.store().session().unwrap().is_some(), "still saved");
    assert_eq!(ana.claims(&Branch::Main).len(), 1);
    ana.end_session(&mut session, 3, &AllowAll).unwrap().unwrap();
    assert_eq!(ana.store().session(), Ok(None));
    assert_eq!(ana.claims(&Branch::Main).len(), 0);
    assert_eq!(words(&ana), "hell!o", "made once");
}

#[test]
fn a_session_ended_again_does_not_take_the_same_typing_of_another_author_as_its_result() {
    let mut ana = flaky(ANA);
    ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap();
    let mut session = ana.begin_session(AUTHOR, 0, &Branch::Main, text(), 1..4, 3).unwrap();
    session.type_text("!", 1);
    ana.store().fail_after(1);
    assert_eq!(
        ana.end_session(&mut session, 2, &AllowAll),
        Err(EndError::Store(Failed))
    );
    ana.store().work();
    // Long after the claim, which no longer blocks him.
    ana.make(AuthorId(8), 200, session.result(), &AllowAll).unwrap();
    let mut opened = Replica::open(SECOND, ana.store().inner.clone(), &AllowAll).unwrap();
    let recovered = opened.recover(&[ANA], 201, &AllowAll).unwrap().step.unwrap();
    assert_eq!(recovered.author, AUTHOR, "the saved session names the id his step took");
    assert_eq!(words(&opened), "hell!!o");
    let result = ana
        .end_session(&mut session, 3, &AllowAll)
        .unwrap()
        .unwrap()
        .step
        .unwrap();
    assert_eq!(result.author, AUTHOR);
    assert_eq!(words(&ana), "hell!!o");
}

#[test]
fn a_crash_before_the_last_one_was_recovered_is_recovered_with_it() {
    let mut first = flaky(ANA);
    first.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap();
    let handed_over = vec![claudia_core::replication::DotRange::of(dot(ANA, 5))];
    let other = first.claim(AUTHOR, 0, &Branch::Main, handed_over).unwrap().id;
    let mut session = first.begin_session(AUTHOR, 0, &Branch::Main, text(), 1..3, 2).unwrap();
    session.type_text("!", 1);
    first.save_session(&session).unwrap();
    // The first crash. The second opening makes the result, then crashes before it releases anything.
    let mut second = reopened(SECOND, first.store());
    second.store().fail_after(2);
    assert_eq!(second.recover(&[ANA], 2, &AllowAll), Err(RecoverError::Store(Failed)));
    assert_eq!(
        words(&second),
        "hello",
        "the result is another opening's step, hidden behind the claim not released"
    );
    assert_eq!(second.claims(&Branch::Main).len(), 2, "nothing released");
    let mut third = reopened(THIRD, second.store());
    let recovered = third.recover(&[ANA, SECOND], 3, &AllowAll).unwrap();
    assert_eq!(
        recovered.step.map(|step| step.id),
        Some(dot(SECOND, 1)),
        "the result the second opening made, made once"
    );
    assert_eq!(words(&third), "hel!lo");
    assert_eq!(third.claims(&Branch::Main).len(), 0);
    let released: Vec<_> = recovered
        .releases
        .iter()
        .map(|release| (release.id.opening, release.kind.clone()))
        .collect();
    let expected =
        [session.claim().unwrap(), other].map(|claim| (THIRD, claudia_core::replication::LockKind::Release { claim }));
    assert_eq!(released, expected, "the session's claim, then the one handed over");
}

/// Ana's "hello world" with Carl's "x" after the "d", which Ana received and Ben did not; Ben's claim of "world",
/// made before Ana's session and received after it, hides the "x" on Ana's replica once she receives it.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a store failure or a held part is the failure wanted"
)]
fn hidden_x() -> (Replica<Flaky>, Replica, claudia_core::replication::LockEntry) {
    let mut ana = flaky(ANA);
    ana.make(AUTHOR, 0, typing(None, "hello world"), &AllowAll).unwrap();
    let mut ben = Replica::new(OpeningId::from_random(0xbe11));
    let mut carl = Replica::new(OpeningId::from_random(0xca11));
    for step in ana.history().steps() {
        ben.receive(step.clone(), &AllowAll).unwrap();
        carl.receive(step.clone(), &AllowAll).unwrap();
    }
    let x = carl
        .make(AUTHOR, 0, typing(Some(dot(ANA, 11)), "x"), &AllowAll)
        .unwrap()
        .clone();
    ana.receive(x, &AllowAll).unwrap();
    let his = ben
        .claim(
            AuthorId(8),
            0,
            &Branch::Main,
            vec![DotRange {
                opening: ANA,
                first: 7,
                last: 11,
            }],
        )
        .unwrap()
        .clone();
    (ana, ben, his)
}

/// A session whose only change was to a character a claim hid makes no step, also when the device dies after its
/// release and the release shows the character meanwhile (Taiga #1115): it was saved with nothing to make.
#[test]
fn a_session_left_with_nothing_to_make_makes_nothing_after_its_release_either() {
    for kept in 0..4 {
        let (mut ana, mut ben, his) = hidden_x();
        let mut session = ana.begin_session(AUTHOR, 0, &Branch::Main, text(), 6..12, 6).unwrap();
        assert!(session.backspace(1), "she deletes the \"x\"");
        ana.save_session(&session).unwrap();
        ana.receive_lock(his.clone(), &AllowAll).unwrap();
        let claim = session.claim().unwrap();
        // The device dies after `kept` writes of the ending.
        ana.store().fail_after(kept);
        let _ = ana.end_session(&mut session, 2, &AllowAll);
        let mut opened = reopened(SECOND, ana.store());
        let released_before = opened
            .lock_entries()
            .iter()
            .any(|entry| entry.kind == claudia_core::replication::LockKind::Release { claim });
        let released = ben.release(AuthorId(8), 3, his.id).unwrap().clone();
        opened.receive_lock(released, &AllowAll).unwrap();
        let recovered = opened.recover(&[ANA], 4, &AllowAll).unwrap();
        if released_before {
            assert_eq!(
                recovered.step, None,
                "nothing made after its release, {kept} writes kept"
            );
            assert_eq!(words(&opened), "hello worldx");
        }
    }
}

/// A result that left out a character hidden behind a claim is the one recovered, though the release made the character
/// show again meanwhile (Taiga #1115): the session was saved as its result was made, not as it began.
#[test]
fn a_result_that_left_out_a_hidden_character_is_recovered_once_after_the_release() {
    let (mut ana, mut ben, his) = hidden_x();
    let mut session = ana.begin_session(AUTHOR, 0, &Branch::Main, text(), 6..12, 6).unwrap();
    session.type_text("y", 1);
    ana.receive_lock(his.clone(), &AllowAll).unwrap();
    // The saved session naming the result and the result are kept; the release is not.
    ana.store().fail_after(2);
    assert_eq!(
        ana.end_session(&mut session, 2, &AllowAll),
        Err(EndError::Store(Failed))
    );
    ana.store().work();
    let released = ben.release(AuthorId(8), 3, his.id).unwrap().clone();
    ana.receive_lock(released, &AllowAll).unwrap();
    assert_eq!(words(&ana), "hello worldyx", "Carl's \"x\" shows again");
    let mut opened = reopened(SECOND, ana.store());
    let recovered = opened.recover(&[ANA], 4, &AllowAll).unwrap();
    assert_eq!(
        recovered.step.map(|step| step.id),
        Some(dot(ANA, 12)),
        "the result made before"
    );
    assert_eq!(words(&opened), "hello worldyx", "made once");
}

/// Unfinished typing that does not belong to the document's file is left out (D3227): nothing of it comes back.
#[test]
fn a_saved_session_forgotten_is_not_recovered() {
    let mut ana = flaky(ANA);
    ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap();
    let mut session = ana.begin_session(AUTHOR, 0, &Branch::Main, text(), 1..4, 3).unwrap();
    session.type_text("!", 1);
    ana.save_session(&session).unwrap();
    ana.forget_saved_session().unwrap();
    let mut opened = reopened(SECOND, ana.store());
    assert_eq!(opened.recover(&[ANA], 3, &AllowAll).unwrap().step, None);
    assert_eq!(words(&opened), "hello");
}

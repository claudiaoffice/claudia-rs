//! What the document host needs of a lock session beyond beginning and ending it (D3120): a session hand-over at the longest
//! time that claims before it releases, sessions that claim nothing while the device is apart, moving a live session
//! onto the offline branch, and when a session is to end.

use claudia_core::replication::{AllowAll, Branch, MakeError, Replica, Session};
use claudia_core::storage::Store;

use super::{ANA, HER, REOPENED, body, hello_world, receive, receive_lock, text};

/// Ana's session on "lo w" of "hello world", her cursor after "lo", "!" typed at second 1.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn typed_session(ana: &mut Replica) -> Session {
    let mut session = ana
        .begin_session(HER, 0, &Branch::Main, body(), 3..7, 2)
        .expect("nothing else holds it");
    session.type_text("!", 1);
    ana.save_session(&session).expect("the store keeps it");
    session
}

/// The longest time: the result is made while the old claim still holds, the new session claims the same words, and
/// only then is the old claim released, so that a colleague who takes the entries in order never sees them free.
#[test]
fn a_session_hand_over_makes_the_result_claims_again_and_only_then_releases() {
    let (mut ana, mut ben, _) = hello_world();
    let mut old = typed_session(&mut ana);
    let old_claim = old.claim().expect("a session on main claims");
    let ended = ana
        .make_result_keeping_claim(&mut old, 10, &AllowAll)
        .expect("the store keeps it")
        .expect("the branch keeps its heads");
    let step = ended.step.expect("the session changed something");
    assert_eq!(text(&ana), "hello! world");
    assert_eq!(ended.names, [(1, step.id)]);
    assert_eq!(ana.claims(&Branch::Main).len(), 1, "the old claim still holds");
    assert!(
        ana.store().session().ok().flatten().is_some(),
        "the saved session stays"
    );
    let new = ana
        .begin_session(HER, 10, &Branch::Main, body(), 3..8, 3)
        .expect("her own claim does not refuse her");
    let release = ana.release(HER, 10, old_claim).expect("the claim is held").clone();
    receive(&mut ben, &step);
    for entry in ana.lock_entries().into_iter().cloned().collect::<Vec<_>>() {
        receive_lock(&mut ben, &entry);
        assert!(!ben.claims(&Branch::Main).is_empty(), "no gap at {entry:?}");
    }
    assert_eq!(
        ben.claims(&Branch::Main)
            .iter()
            .map(|claim| Some(claim.id))
            .collect::<Vec<_>>(),
        [new.claim()]
    );
    assert!(release.id > new.claim().expect("a session on main claims"));
}

/// When the new claim is refused, ending the old session as usual finds the result made and does not make it again.
#[test]
fn ending_a_session_whose_hand_over_result_was_made_makes_it_once() {
    let (mut ana, _, _) = hello_world();
    let mut session = typed_session(&mut ana);
    let made = ana
        .make_result_keeping_claim(&mut session, 10, &AllowAll)
        .expect("the store keeps it")
        .and_then(|ended| ended.step);
    let steps = ana.history().steps().len();
    let ended = ana
        .end_session(&mut session, 11, &AllowAll)
        .expect("the store keeps it")
        .expect("the branch keeps its heads");
    assert_eq!(ended.step, made, "the same result");
    assert_eq!(ana.history().steps().len(), steps, "no step made twice");
    assert_eq!(
        ana.claims(&Branch::Main),
        [] as [&claudia_core::replication::LockEntry; 0]
    );
    assert!(
        ana.store().session().ok().flatten().is_none(),
        "the saved session is cleared"
    );
}

/// A crash right after the session hand-over's result: the next opening finds it made, and releases the old claim.
#[test]
fn a_crash_after_the_hand_over_result_makes_it_once_and_releases_the_claim() {
    let (mut ana, _, _) = hello_world();
    let mut session = typed_session(&mut ana);
    ana.make_result_keeping_claim(&mut session, 10, &AllowAll)
        .expect("the store keeps it");
    let steps = ana.history().steps().len();
    let mut opened = Replica::open(REOPENED, ana.store().clone(), &AllowAll).expect("her store opens");
    let recovered = opened
        .recover(&[ANA], 20, &AllowAll)
        .expect("the saved session is whole");
    assert_eq!(opened.history().steps().len(), steps, "the result is not made twice");
    assert_eq!(text(&opened), "hello! world");
    assert_eq!(recovered.releases.len(), 1);
    assert_eq!(
        opened.claims(&Branch::Main),
        [] as [&claudia_core::replication::LockEntry; 0]
    );
}

/// Apart (D3120): the session is saved onto the offline branch with its claim, then ended as usual: the result starts
/// the offline branch, main keeps what it had, and the claim is released on main.
#[test]
fn a_session_moved_onto_the_offline_branch_ends_there_and_is_released_on_main() {
    let (mut ana, _, _) = hello_world();
    let mut session = typed_session(&mut ana);
    let offline = Branch::From(ana.main().heads().clone());
    ana.move_session(&mut session, offline.clone())
        .expect("the store keeps it");
    assert_eq!(session.branch(), &offline);
    assert!(session.claim().is_some(), "it keeps its claim");
    let step = ana
        .end_session(&mut session, 10, &AllowAll)
        .expect("the store keeps it")
        .and_then(|ended| ended.step)
        .expect("the session changed something");
    assert_eq!(text(&ana), "hello world", "main keeps what it had");
    let started = Branch::Id(step.id);
    assert_eq!(
        ana.branch(&started)
            .content()
            .text(&body())
            .map(claudia_core::replication::Sequence::text),
        Some("hello! world".to_owned())
    );
    assert!(ana.claims(&Branch::Main).is_empty(), "released on main");
}

/// A kill once the session was moved: recovery ends it onto the offline branch it names.
#[test]
fn a_session_moved_onto_the_offline_branch_is_recovered_there() {
    let (mut ana, _, _) = hello_world();
    let mut session = typed_session(&mut ana);
    ana.move_session(&mut session, Branch::From(ana.main().heads().clone()))
        .expect("the store keeps it");
    let mut opened = Replica::open(REOPENED, ana.store().clone(), &AllowAll).expect("her store opens");
    let step = opened
        .recover(&[ANA], 20, &AllowAll)
        .expect("the saved session is whole")
        .step
        .expect("the session changed something");
    assert_eq!(text(&opened), "hello world", "main keeps what it had");
    assert_eq!(
        opened
            .branch(&Branch::Id(step.id))
            .content()
            .text(&body())
            .map(claudia_core::replication::Sequence::text),
        Some("hello! world".to_owned())
    );
}

/// While apart, sessions claim nothing, on the offline branch before and after its first step; on main the kernel
/// refuses a session that claims nothing, by either of main's names.
#[test]
fn a_session_that_claims_nothing_is_begun_off_main_only() {
    let (mut ana, _, _) = hello_world();
    let offline = Branch::From(ana.main().heads().clone());
    let mut first = ana
        .begin_unclaimed_session(HER, 1, &offline, body(), 0..5, 5)
        .expect("nothing holds it");
    assert_eq!(first.claim(), None);
    first.type_text("!", 2);
    let step = ana
        .end_session(&mut first, 3, &AllowAll)
        .expect("the store keeps it")
        .and_then(|ended| ended.step)
        .expect("the session changed something");
    let started = Branch::Id(step.id);
    let second = ana
        .begin_unclaimed_session(HER, 4, &started, body(), 0..5, 5)
        .expect("nothing holds it");
    assert_eq!(second.claim(), None, "a started branch claims nothing either");
    assert!(ana.lock_entries().is_empty(), "no claim, no release");
    let main_by_id = Branch::Id(ana.history().creating_step().expect("the document is here"));
    for main in [Branch::Main, main_by_id] {
        assert!(matches!(
            ana.begin_unclaimed_session(HER, 5, &main, body(), 0..5, 5),
            Err(MakeError::Unclaimed)
        ));
    }
}

/// A session ends at the idle time after its last keystroke, and at the latest at the longest time after it began
/// (D3028, D3069): the deadline is the first second at which [`Session::is_over`] says so.
#[test]
fn a_sessions_deadline_is_the_first_second_it_is_over() {
    let (mut ana, _, _) = hello_world();
    let (idle, longest) = (2, 10);
    let mut session = ana
        .begin_session(HER, 10, &Branch::Main, body(), 3..7, 2)
        .expect("nothing else holds it");
    let check = |session: &Session, expected: u64| {
        assert_eq!(session.deadline(idle, longest), expected);
        assert!(session.is_over(expected, idle, longest));
        assert!(!session.is_over(expected - 1, idle, longest));
    };
    check(&session, 12);
    session.type_text("a", 11);
    check(&session, 13);
    session.type_text("b", 19);
    check(&session, 20);
}

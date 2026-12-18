//! A lock session names its characters for the typing window (D3120): new ones by local numbers, never used twice in
//! a session, kept ones by their dots; at the end, which dot each new one became.

use claudia_core::replication::{AllowAll, Branch, Dot, Replica, Session};

use super::{ANA, HER, at, body, hello_world, text};

/// Ana's session on "lo w" of "hello world", her cursor after "lo".
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn session(ana: &mut Replica) -> Session {
    ana.begin_session(HER, 0, &Branch::Main, body(), 3..7, 2)
        .expect("nothing else holds it")
}

#[test]
fn typing_gives_the_first_character_typed_the_next_local_number() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    assert_eq!(session.type_text("ab", 1), Some(1));
    assert_eq!(session.type_text("c", 1), Some(3));
    assert_eq!(session.type_text("", 1), None, "nothing typed, nothing named");
}

/// D3120: a number undone is never given again, so a window that still holds it cannot name another character.
#[test]
fn a_local_number_undone_is_never_given_again() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    assert_eq!(session.type_text("ab", 1), Some(1));
    assert!(session.undo());
    assert_eq!(session.type_text("c", 1), Some(3));
}

/// D3120: at the end, each new character that is left is named by the dot it became, in the order they stand: the
/// k-th takes the result's counter plus k. Those typed and deleted again get none.
#[test]
fn ending_a_session_names_the_dot_each_new_character_became() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    session.type_text(",teh", 1);
    assert!(session.backspace(1));
    assert!(session.backspace(1));
    session.type_text("he", 1);
    let Ok(Some(ended)) = ana.end_session(&mut session, 10, &AllowAll) else {
        panic!("the session ends");
    };
    let step = ended.step.expect("the session changed something");
    let dot = |k: u64| Dot {
        opening: ANA,
        counter: step.id.counter + k,
    };
    assert_eq!(ended.names, [(1, dot(0)), (2, dot(1)), (5, dot(2)), (6, dot(3))]);
    assert_eq!(text(&ana), "hello,the world");
    assert_eq!(at(&ana, 7), dot(2), "the dot named 5 is the 'h' typed last");
}

/// A redo brings back the characters undone with their numbers, and the next number still follows them all.
#[test]
fn a_redo_brings_back_the_numbers_undone() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    session.type_text("ab", 1);
    assert!(session.undo());
    assert!(session.redo());
    assert_eq!(session.type_text("c", 1), Some(3));
    let Ok(Some(ended)) = ana.end_session(&mut session, 10, &AllowAll) else {
        panic!("the session ends");
    };
    let locals: Vec<u64> = ended.names.iter().map(|&(local, _)| local).collect();
    assert_eq!(locals, [1, 2, 3]);
}

/// A session that changed nothing makes no step and names nothing.
#[test]
fn a_session_that_changed_nothing_names_nothing() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    let Ok(Some(ended)) = ana.end_session(&mut session, 10, &AllowAll) else {
        panic!("the session ends");
    };
    assert_eq!(ended.step, None);
    assert!(ended.names.is_empty());
}

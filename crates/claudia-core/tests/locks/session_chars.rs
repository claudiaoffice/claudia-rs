//! A lock session's characters named by id (D3120): the cursor put right after one, a range of them deleted as one
//! undo unit, the character the cursor is after, and the ids of the stretch for the preview.

use claudia_core::replication::{AllowAll, Branch, Dot, Primitive, Replica, Session, SessionChar};

use super::{HER, at, body, hello_world};

/// Ana's session on the visible characters `stretch` of "hello world", her cursor `cursor` characters into it.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn session_on(ana: &mut Replica, stretch: std::ops::Range<usize>, cursor: usize) -> Session {
    ana.begin_session(HER, 0, &Branch::Main, body(), stretch, cursor)
        .expect("nothing else holds it")
}

/// Ana's session on "lo w" of "hello world" (positions 3 to 6), her cursor after "lo"; the "l" at 2 is before it.
fn session(ana: &mut Replica) -> Session {
    session_on(ana, 3..7, 2)
}

fn kept(ana: &Replica, position: usize) -> SessionChar {
    SessionChar::Dot(at(ana, position))
}

#[test]
fn the_cursor_goes_right_after_a_kept_character() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    assert!(session.move_after(Some(kept(&ana, 5))));
    assert_eq!(session.cursor(), 3, "after \"lo \"");
}

#[test]
fn the_cursor_goes_right_after_the_character_before_the_stretch() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    assert!(session.move_after(Some(kept(&ana, 2))));
    assert_eq!(session.cursor(), 0);
}

#[test]
fn the_cursor_goes_right_after_a_new_character() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    assert_eq!(session.type_text("ab", 1), Some(1));
    assert!(session.move_after(Some(SessionChar::Local(1))));
    assert_eq!(session.cursor(), 3, "after \"loa\"");
}

#[test]
fn a_character_outside_the_locked_text_leaves_the_cursor_where_it_is() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    assert!(!session.move_after(Some(kept(&ana, 8))));
    assert!(
        !session.move_after(Some(SessionChar::Local(1))),
        "no character was typed"
    );
    assert!(!session.move_after(None), "the stretch does not start at the head");
    assert_eq!(session.cursor(), 2);
}

#[test]
fn the_head_is_in_a_session_whose_stretch_starts_there() {
    let (mut ana, _, _) = hello_world();
    let mut session = session_on(&mut ana, 0..3, 2);
    assert_eq!(session.before_stretch(), None);
    assert!(session.move_after(None));
    assert_eq!(session.cursor(), 0);
    assert_eq!(session.caret(), None, "the cursor is after no character");
}

/// After a kept character the session deleted, the cursor goes where its tombstone stands.
#[test]
fn the_cursor_goes_where_a_deleted_kept_character_stood() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    let o = kept(&ana, 4);
    assert!(session.backspace(1));
    assert!(session.backspace(1));
    session.move_to(1);
    assert!(session.move_after(Some(o)));
    assert_eq!(session.cursor(), 0, "\"lo\" is gone");
}

#[test]
fn the_caret_is_the_character_the_cursor_is_after() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    assert_eq!(session.caret(), Some(kept(&ana, 4)));
    session.move_to(0);
    assert_eq!(session.caret(), Some(kept(&ana, 2)), "the character before the stretch");
    session.type_text("x", 1);
    assert_eq!(session.caret(), Some(SessionChar::Local(1)));
}

#[test]
fn the_locked_text_contains_its_kept_and_new_characters_only() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    session.type_text("ab", 1);
    assert!(session.backspace(1));
    assert!(session.contains(kept(&ana, 3)));
    assert!(session.contains(SessionChar::Local(1)));
    assert!(!session.contains(SessionChar::Local(2)), "typed and deleted again");
    assert!(
        !session.contains(kept(&ana, 2)),
        "the character before the stretch is not the session's to delete"
    );
    assert!(!session.contains(kept(&ana, 7)));
}

#[test]
fn deleting_a_range_removes_every_character_from_one_end_to_the_other_and_leaves_the_cursor_at_its_start() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    session.type_text("ab", 1);
    let space = kept(&ana, 5);
    assert!(
        session.delete_range(space, SessionChar::Local(2), 2),
        "either end first"
    );
    assert_eq!(session.preview(), "loaw");
    assert_eq!(session.cursor(), 3);
    let Ok(Some(ended)) = ana.end_session(&mut session, 10, &AllowAll) else {
        panic!("the session ends");
    };
    let step = ended.step.expect("the session changed something");
    assert_eq!(
        step.payload.0,
        [
            Primitive::Insert {
                sequence: body(),
                after: Some(at(&ana, 4)),
                text: "a".to_owned(),
            },
            Primitive::Delete {
                sequence: body(),
                ranges: vec![claudia_core::replication::DotRange::of(match space {
                    SessionChar::Dot(dot) => dot,
                    SessionChar::Local(_) => unreachable!("a kept character"),
                })],
            },
        ]
    );
}

#[test]
fn a_range_with_an_end_outside_the_locked_text_deletes_nothing() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    assert!(!session.delete_range(kept(&ana, 2), kept(&ana, 4), 1));
    assert!(!session.delete_range(kept(&ana, 4), kept(&ana, 8), 1));
    assert_eq!(session.preview(), "lo w");
    assert_eq!(session.cursor(), 2);
}

/// A range deleted is one keystroke: one undo brings it all back, and it joins a series of deletes before it.
#[test]
fn a_range_deleted_is_undone_at_once_with_the_deletes_before_it() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    session.type_text("ab", 1);
    assert!(session.backspace(2));
    assert!(session.delete_range(kept(&ana, 3), kept(&ana, 5), 2));
    assert_eq!(session.preview(), "w");
    assert!(session.undo());
    assert_eq!(session.preview(), "loab w");
}

#[test]
fn the_stretch_is_named_by_its_ids_and_the_character_before_it() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    session.type_text("x", 1);
    assert!(session.delete_forward(1));
    let ids: Vec<Dot> = (3..7).map(|position| at(&ana, position)).collect();
    assert_eq!(session.before_stretch(), Some(at(&ana, 2)));
    assert_eq!(
        session.stretch_ids(),
        ids,
        "kept characters, deleted ones included; new ones have no id"
    );
}

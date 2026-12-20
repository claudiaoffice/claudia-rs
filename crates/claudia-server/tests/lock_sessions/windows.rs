//! One live session per device, which follows the window that typed last (D3120): another window is refused where it
//! touches the held characters and takes the lock over elsewhere; the session ends when its window leaves or moves its
//! caret out of it, and at Ctrl-Z with nothing left to undo in it.

use claudia_core::replication::LockKind;
use claudia_server::host::{
    EditRefusal, Holder, ProvisionalId, ShownTextOperation, TextEdit, WindowCharId, WindowEvent,
};

use super::device::{Device, Event, locks, told};

const DOG: &str = "The quick brown fox jumps over the lazy dog";

fn provisional(session: u64, local: u64) -> WindowCharId {
    WindowCharId::Provisional(ProvisionalId { session, local })
}

/// Ana's device with two windows, the first having typed " red" after "brown".
fn red_typed(
    test: &str,
    paragraphs: &[&str],
) -> (Device, claudia_server::host::WindowId, claudia_server::host::WindowId) {
    let mut ana = Device::new(test, paragraphs);
    let (first, second) = (ana.attach(), ana.attach());
    let brown = ana.after("brown");
    ana.type_after(first, Some(brown), " red");
    (ana, first, second)
}

#[test]
fn a_letter_of_the_other_window_inside_the_held_words_is_refused() {
    let (mut ana, _, second) = red_typed("refused", &[DOG]);
    let quick = ana.after("quick");
    let edit = TextEdit {
        after: Some(quick),
        remove: None,
        text: "x".to_owned(),
    };
    let (refused, events) = ana.edit(second, edit);
    assert_eq!(
        refused,
        Err(EditRefusal::Locked {
            holder: Holder::OtherWindow
        })
    );
    assert!(events.is_empty(), "nothing changed");
    ana.tick(200);
    assert_eq!(ana.ben_text(), "The quick brown red fox jumps over the lazy dog");
}

#[test]
fn a_provisional_id_of_the_other_windows_session_is_not_found() {
    let (mut ana, _, second) = red_typed("not-found", &[DOG]);
    let edit = TextEdit {
        after: Some(provisional(1, 2)),
        remove: None,
        text: "x".to_owned(),
    };
    assert_eq!(ana.edit(second, edit).0, Err(EditRefusal::NotFound));
}

#[test]
fn typing_outside_the_held_words_in_the_other_window_takes_the_lock_over() {
    let (mut ana, first, second) = red_typed("take-over", &[DOG, "Far away"]);
    let away = ana.after("away");
    let edit = TextEdit {
        after: Some(away),
        remove: None,
        text: "!".to_owned(),
    };
    let (done, events) = ana.edit(second, edit);
    assert_eq!(done.map(|done| done.caret), Ok(Some(provisional(2, 1))));
    assert!(matches!(
        told(&events, first).as_slice(),
        [WindowEvent::Named { session: 1, .. }]
    ));
    assert_eq!(told(&events, second), []);
    let kinds: Vec<_> = locks(&events).into_iter().map(|entry| entry.kind).collect();
    assert!(
        matches!(kinds.as_slice(), [LockKind::Release { .. }, LockKind::Claim { .. }]),
        "the first window's release, then the second's claim: {kinds:?}"
    );
    assert_eq!(
        ana.ben_text(),
        "The quick brown red fox jumps over the lazy dog¶Far away"
    );
    // The first window is the other window now.
    let edit = TextEdit {
        after: Some(away),
        remove: None,
        text: "?".to_owned(),
    };
    assert!(matches!(ana.edit(first, edit).0, Err(EditRefusal::Locked { .. })));
}

/// Backspace at the start of "world" deletes its break, after the last character the first window holds: no text goes
/// in, so it touches nothing held (D3121), and it takes the lock over.
#[test]
fn backspace_joins_a_paragraph_whose_end_is_held_in_the_other_window() {
    let mut ana = Device::new("join", &["Hello", "world"]);
    let (first, second) = (ana.attach(), ana.attach());
    let hello = ana.after("Hello");
    ana.type_after(first, Some(hello), " there");
    let WindowCharId::Real(o) = hello else {
        panic!("a real id");
    };
    let world_break = WindowCharId::Real(claudia_core::replication::Dot {
        counter: o.counter + 1,
        ..o
    });
    let edit = TextEdit {
        after: Some(hello),
        remove: Some((world_break, world_break)),
        text: String::new(),
    };
    let (done, _) = ana.edit(second, edit);
    assert!(done.is_ok(), "{done:?}");
    ana.tick(200);
    assert_eq!(ana.ben_text(), "Hello thereworld");
}

#[test]
fn the_end_of_one_paragraph_and_the_start_of_the_next_can_be_typed_in_at_once() {
    let mut ana = Device::new("both-ends", &["Hello", "world"]);
    let (first, second) = (ana.attach(), ana.attach());
    let hello = ana.after("Hello");
    ana.type_after(first, Some(hello), " there");
    let WindowCharId::Real(o) = hello else {
        panic!("a real id");
    };
    let world_break = WindowCharId::Real(claudia_core::replication::Dot {
        counter: o.counter + 1,
        ..o
    });
    ana.type_after(second, Some(world_break), "big ");
    ana.tick(200);
    assert_eq!(ana.ben_text(), "Hello there¶big world");
}

/// Whether `events` change no window's text and make nothing: at most where the other windows are, which presence tells
/// (`presence.rs`).
fn changes_no_text(events: &[Event]) -> bool {
    events
        .iter()
        .all(|event| matches!(event, Event::Window(_, WindowEvent::People(_) | WindowEvent::Held(_))))
}

#[test]
fn the_caret_moved_out_of_the_session_ends_it() {
    let (mut ana, first, second) = red_typed("look", &[DOG]);
    let quick = ana.after("quick");
    assert!(
        changes_no_text(&ana.look(first, Some(quick))),
        "\"quick\" is held: the session stays"
    );
    assert!(
        changes_no_text(&ana.look(first, Some(provisional(1, 2)))),
        "inside what was typed"
    );
    let dog = ana.after("dog");
    assert!(
        changes_no_text(&ana.look(second, Some(dog))),
        "the other window's caret changes nothing"
    );
    assert!(
        changes_no_text(&ana.look(first, Some(provisional(7, 1)))),
        "an id not here changes nothing"
    );
    let events = ana.look(first, Some(dog));
    assert!(matches!(
        told(&events, first).as_slice(),
        [WindowEvent::Named { session: 1, .. }]
    ));
    assert_eq!(ana.ben_text(), "The quick brown red fox jumps over the lazy dog");
    assert_eq!(ana.ben_claims(), []);
    assert_eq!(ana.deadline(), None);
}

#[test]
fn the_caret_at_the_head_of_the_text_is_out_of_a_session_that_does_not_start_there() {
    let (mut ana, first, _) = red_typed("look-head", &[DOG]);
    ana.look(first, None);
    assert_eq!(ana.deadline(), None);
}

#[test]
fn closing_the_window_ana_types_in_ends_the_session_at_once() {
    let (mut ana, first, second) = red_typed("detach", &[DOG]);
    let events = ana.detach(first);
    assert!(told(&events, first).is_empty(), "the window is gone");
    assert_eq!(ana.ben_text(), "The quick brown red fox jumps over the lazy dog");
    assert_eq!(ana.ben_claims(), []);
    let quick = ana.after("quick");
    ana.type_after(second, Some(quick), "x");
    ana.tick(200);
    assert_eq!(ana.ben_text(), "The quickx brown red fox jumps over the lazy dog");
}

#[test]
fn closing_another_window_leaves_the_session() {
    let (mut ana, _, second) = red_typed("detach-other", &[DOG]);
    assert_eq!(ana.detach(second), []);
    assert_eq!(ana.deadline(), Some(102));
}

#[test]
fn ctrl_z_with_nothing_left_to_undo_in_the_session_ends_it() {
    let (mut ana, first, second) = red_typed("undo", &[DOG]);
    assert!(ana.undo(second).is_empty(), "not the other window's session");
    let undone = ana.undo(first);
    // The other window sees the preview without " red" (Taiga #1054); what follows is the first window's.
    let undone: Vec<Event> = undone
        .into_iter()
        .filter(|event| !matches!(event, Event::Window(to, WindowEvent::Previews(_)) if *to == second))
        .collect();
    assert!(
        matches!(undone.as_slice(), [Event::Window(to, WindowEvent::Text { cause: None, operations })]
            if *to == first && matches!(operations.as_slice(), [ShownTextOperation::Delete { .. }])),
        "\" red\" undone inside the session, and taken out of the window's text: {undone:?}"
    );
    let events = ana.undo(first);
    assert!(matches!(
        told(&events, first).as_slice(),
        [WindowEvent::Named { session: 1, .. }]
    ));
    assert_eq!(ana.ben_text(), DOG);
    assert_eq!(ana.deadline(), None);
}

/// A window the document host detached, as one that fell behind, may still send: its edits are refused, and it begins
/// no session that would outlive it.
#[test]
fn a_detached_window_neither_edits_nor_holds_a_session() {
    let mut ana = Device::new("detached-edits", &[DOG]);
    let (first, _) = (ana.attach(), ana.attach());
    ana.detach(first);
    let brown = ana.after("brown");
    let edit = TextEdit {
        after: Some(brown),
        remove: None,
        text: " red".to_owned(),
    };
    assert_eq!(ana.edit(first, edit).0, Err(EditRefusal::DocumentClosing));
    assert_eq!(ana.deadline(), None);
}

/// An edit of the other window that is not made, as it names a character not here, takes no lock over.
#[test]
fn an_edit_of_the_other_window_that_is_not_found_takes_nothing_over() {
    let (mut ana, first, second) = red_typed("not-found-keeps", &[DOG]);
    let WindowCharId::Real(dog) = ana.after("dog") else {
        panic!("a real id");
    };
    let missing = WindowCharId::Real(claudia_core::replication::Dot {
        counter: dog.counter + 100,
        ..dog
    });
    let edit = TextEdit {
        after: Some(missing),
        remove: None,
        text: "x".to_owned(),
    };
    let (refused, events) = ana.edit(second, edit);
    assert_eq!(refused, Err(EditRefusal::NotFound));
    assert_eq!(told(&events, first), [], "the first window's session goes on");
    assert_eq!(ana.deadline(), Some(102));
}

/// An edit of the window that types, after a character not here, is not made, and its session goes on.
#[test]
fn an_edit_of_the_window_that_types_that_is_not_found_is_refused_and_its_session_goes_on() {
    let (mut ana, first, _) = red_typed("not-found-own", &[DOG]);
    let WindowCharId::Real(dog) = ana.after("dog") else {
        panic!("a real id");
    };
    let missing = WindowCharId::Real(claudia_core::replication::Dot {
        counter: dog.counter + 100,
        ..dog
    });
    let edit = TextEdit {
        after: Some(missing),
        remove: None,
        text: "x".to_owned(),
    };
    let (refused, events) = ana.edit(first, edit);
    assert_eq!(refused, Err(EditRefusal::NotFound));
    assert_eq!(told(&events, first), [], "nothing ends");
    assert_eq!(ana.deadline(), Some(102), "the session goes on");
}

/// Backspace at the start of the session stretch deletes the character before it, which the session holds but may not
/// delete: the session ends, and a new one begins around the caret (D3028, typing past the edge).
#[test]
fn typing_past_the_edge_of_the_stretch_ends_the_session_and_begins_another() {
    let mut ana = Device::new("past-the-edge", &["Once The quick brown fox"]);
    let window = ana.attach();
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    let once = ana.after("Once");
    let WindowCharId::Real(e) = once else {
        panic!("a real id");
    };
    let space = WindowCharId::Real(claudia_core::replication::Dot {
        counter: e.counter + 1,
        ..e
    });
    let edit = TextEdit {
        after: Some(once),
        remove: Some((space, space)),
        text: String::new(),
    };
    let (done, events) = ana.edit(window, edit);
    assert!(matches!(
        told(&events, window).as_slice(),
        [WindowEvent::Named { session: 1, .. }]
    ));
    assert_eq!(done.map(|done| done.caret), Ok(Some(once)));
    ana.tick(200);
    assert_eq!(ana.ben_text(), "OnceThe quick brown red fox");
}

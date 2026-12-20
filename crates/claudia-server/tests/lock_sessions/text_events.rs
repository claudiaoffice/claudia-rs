//! The windows' text events (Taiga #1053; the design skeleton's Q4, D3127): each window is sent what takes the text it
//! holds to what it should show, whatever brought the change: its own typing, another window, another device's step,
//! a pending step released, a lost lock, going apart, a window that leaves. Every test keeps each window as the
//! browser does ([`WindowMirror`]) and checks what it then shows.

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, DotRange, LockEntry, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica,
    Step,
};
use claudia_server::host::{
    ProvisionalId, RequestToken, ShownChunk, ShownTextOperation, TextEdit, WindowCharId, WindowEvent,
};

use super::device::{Device, Event, text_key, told};
use super::window_mirror::WindowMirror;

const DOG: &str = "The quick brown fox jumps over the lazy dog";
const FAR: &str = "Far away";
const CARL: OpeningId = OpeningId::from_random(0xca11);

fn token(id: &str) -> RequestToken {
    RequestToken(id.to_owned())
}

fn typing(after: Option<WindowCharId>, text: &str) -> TextEdit {
    TextEdit {
        after,
        remove: None,
        text: text.replace('¶', &PARAGRAPH_BREAK.to_string()),
    }
}

fn provisional(session: u64, local: u64) -> WindowCharId {
    WindowCharId::Provisional(ProvisionalId { session, local })
}

#[expect(clippy::panic, reason = "a helper of the tests")]
fn dot(id: WindowCharId) -> Dot {
    let WindowCharId::Real(dot) = id else {
        panic!("a real id");
    };
    dot
}

/// Carl's replica, with every step Ben has and none of the lock entries.
fn carl(ana: &Device) -> Replica {
    let mut carl = Replica::new(CARL);
    for step in ana.ben.history().steps() {
        let Ok(_) = carl.receive(step.clone(), &AllowAll);
    }
    carl
}

/// Carl's step that puts `text` after `after`, made without his having seen any of Ana's claims.
#[expect(clippy::expect_used, reason = "a helper of the tests")]
fn carl_types(ana: &Device, after: WindowCharId, text: &str) -> Step<Primitives> {
    let insert = Primitives(vec![Primitive::Insert {
        sequence: text_key(),
        after: Some(dot(after)),
        text: text.to_owned(),
    }]);
    carl(ana)
        .make(AuthorId(3), ana.now, insert, &AllowAll)
        .expect("nothing holds it at Carl's")
        .clone()
}

/// The text events for `window` among `events`.
fn texts(events: &[Event], window: claudia_server::host::WindowId) -> Vec<WindowEvent> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Window(to, event @ WindowEvent::Text { .. }) if *to == window => Some(event.clone()),
            _ => None,
        })
        .collect()
}

/// Must not break: E18.3. The key risk of the text events (Taiga #1053): the window that types must see its own
/// letters at once, named as its next edit names them, and recognise them by its request.
#[test]
fn must_not_break_own_typing_comes_back_with_its_request_as_cause_and_provisional_ids() {
    let mut ana = Device::new("text-own-typing", &[DOG]);
    let (window, shown) = ana.attach_shown();
    let mut mirror = WindowMirror::new(window, &shown);
    let brown = ana.after("brown");
    let (done, events) = ana.edit_for(window, token("7"), typing(Some(brown), " red"));
    assert_eq!(done.unwrap().caret, Some(provisional(1, 4)));
    assert_eq!(
        mirror.apply(&events),
        [WindowEvent::Text {
            cause: Some(token("7")),
            operations: vec![ShownTextOperation::Insert {
                after: Some(brown),
                chunk: ShownChunk {
                    first: provisional(1, 1),
                    text: " red".to_owned(),
                },
            }],
        }]
    );
    let (_, events) = ana.edit_for(window, token("\"8\""), typing(Some(provisional(1, 4)), "!"));
    let applied = mirror.apply(&events);
    let [WindowEvent::Text { cause, .. }] = applied.as_slice() else {
        panic!("one text event: {events:?}");
    };
    assert_eq!(cause, &Some(token("\"8\"")));
    assert_eq!(mirror.text(), "The quick brown red! fox jumps over the lazy dog");
    // The idle time: the release renames, and nothing the window holds changes.
    let events = ana.tick(103);
    assert_eq!(mirror.apply(&events), []);
    assert!(matches!(
        told(&events, window).as_slice(),
        [WindowEvent::Named { session: 1, .. }]
    ));
    assert_eq!(mirror.text(), ana.ben_text());
    assert!(mirror.all_real(), "renamed: {:?}", mirror.ids());
}

#[test]
fn another_window_sees_the_typing_once_the_session_ends_as_real_ids_and_no_cause() {
    let mut ana = Device::new("text-other-window", &[DOG]);
    let (first, shown) = ana.attach_shown();
    let (second, _) = ana.attach_shown();
    let mut other = WindowMirror::new(second, &shown);
    let brown = ana.after("brown");
    let (_, events) = ana.edit_for(first, token("1"), typing(Some(brown), " red"));
    assert_eq!(
        other.apply(&events),
        [],
        "the other window sees the preview only (Taiga #1054)"
    );
    let events = ana.tick(103);
    let applied = other.apply(&events);
    let [
        WindowEvent::Text {
            cause: None,
            operations,
        },
    ] = applied.as_slice()
    else {
        panic!("one text event, caused by no request of this window: {events:?}");
    };
    assert!(matches!(
        operations.as_slice(),
        [ShownTextOperation::Insert { after: Some(after), chunk }] if *after == brown && chunk.text == " red"
    ));
    assert_eq!(other.text(), ana.ben_text());
    assert!(other.all_real());
}

#[test]
fn another_devices_step_shows_in_every_window_beside_the_live_session() {
    let mut ana = Device::new("text-peer-step", &[DOG]);
    let (typing_window, shown) = ana.attach_shown();
    let (watching, _) = ana.attach_shown();
    let mut typed = WindowMirror::new(typing_window, &shown);
    let mut watched = WindowMirror::new(watching, &shown);
    let brown = ana.after("brown");
    let (_, events) = ana.edit_for(typing_window, token("1"), typing(Some(brown), " red"));
    typed.apply(&events);
    let dog = ana.after("dog");
    let events = ana.receive_step(&carl_types(&ana, dog, "!"));
    for mirror in [&mut typed, &mut watched] {
        let applied = mirror.apply(&events);
        let [
            WindowEvent::Text {
                cause: None,
                operations,
            },
        ] = applied.as_slice()
        else {
            panic!("one text event: {events:?}");
        };
        assert!(matches!(
            operations.as_slice(),
            [ShownTextOperation::Insert { after: Some(after), chunk }] if *after == dog && chunk.text == "!"
        ));
    }
    assert_eq!(typed.text(), "The quick brown red fox jumps over the lazy dog!");
    assert_eq!(watched.text(), "The quick brown fox jumps over the lazy dog!");
}

#[test]
fn another_devices_step_pending_behind_the_claim_shows_at_the_release() {
    let mut ana = Device::new("text-released", &[DOG]);
    let (window, shown) = ana.attach_shown();
    let mut mirror = WindowMirror::new(window, &shown);
    let fox = ana.after("fox");
    let quick = ana.after("quick");
    let carls = carl_types(&ana, quick, "est");
    mirror.apply(&ana.edit_for(window, token("1"), typing(Some(fox), "es")).1);
    let events = ana.receive_step(&carls);
    assert_eq!(
        mirror.apply(&events),
        [],
        "Carl's step waits behind Ana's claim on \"quick\""
    );
    let events = ana.tick(103);
    mirror.apply(&events);
    assert_eq!(mirror.text(), "The quickest brown foxes jumps over the lazy dog");
    let (fresh, text) = ana.attach_shown();
    assert_eq!(
        mirror.ids(),
        WindowMirror::new(fresh, &text).ids(),
        "what a window attached now is shown"
    );
}

/// Carl's claim on the words of `ranges`, made without his having seen any of Ana's lock entries.
#[expect(clippy::expect_used, reason = "a helper of the tests")]
fn carl_claims(ana: &Device, holds: Vec<DotRange>) -> LockEntry {
    carl(ana)
        .claim(AuthorId(3), ana.now, &Branch::Main, holds)
        .expect("nothing holds it at Carl's")
        .clone()
}

#[test]
fn a_lost_lock_leaves_the_words_shown_in_every_window_of_the_author() {
    let mut ana = Device::new("text-lost", &[DOG]);
    let (typing_window, shown) = ana.attach_shown();
    let (watching, _) = ana.attach_shown();
    let mut typed = WindowMirror::new(typing_window, &shown);
    let mut watched = WindowMirror::new(watching, &shown);
    // A first session and its release, so that Ana's next claim has a greater stamp than Carl's.
    let dog = ana.after("dog");
    typed.apply(&ana.edit_for(typing_window, token("1"), typing(Some(dog), "s")).1);
    let events = ana.tick(110);
    typed.apply(&events);
    watched.apply(&events);
    let brown = dot(ana.after("brown"));
    let carls = carl_claims(
        &ana,
        vec![DotRange {
            opening: brown.opening,
            first: brown.counter - 4,
            last: brown.counter,
        }],
    );
    typed.apply(
        &ana.edit_for(
            typing_window,
            token("2"),
            typing(Some(WindowCharId::Real(brown)), " red"),
        )
        .1,
    );
    let events = ana.receive_lock(&carls);
    assert!(matches!(
        told(&events, typing_window).as_slice(),
        [WindowEvent::Named { .. }, WindowEvent::Waiting { .. }]
    ));
    assert_eq!(typed.apply(&events), [], "the typing window keeps its words, renamed");
    watched.apply(&events);
    let shown = "The quick brown red fox jumps over the lazy dogs";
    assert_eq!(typed.text(), shown);
    assert_eq!(
        watched.text(),
        shown,
        "the author's pending step shows in each of their windows (D3075)"
    );
    assert_eq!(typed.ids(), watched.ids());
}

#[test]
fn going_apart_changes_nothing_the_windows_show_but_the_other_window_now_sees_the_result() {
    let mut ana = Device::new("text-apart", &[DOG]);
    let (typing_window, shown) = ana.attach_shown();
    let (watching, _) = ana.attach_shown();
    let mut typed = WindowMirror::new(typing_window, &shown);
    let mut watched = WindowMirror::new(watching, &shown);
    let brown = ana.after("brown");
    typed.apply(&ana.edit_for(typing_window, token("1"), typing(Some(brown), " red")).1);
    let events = ana.device_apart();
    assert_eq!(typed.apply(&events), []);
    watched.apply(&events);
    assert_eq!(typed.text(), "The quick brown red fox jumps over the lazy dog");
    assert_eq!(typed.ids(), watched.ids(), "both show the result on the offline branch");
}

/// Enter at the very start of "Far away" (D3121, Q8): the new break goes before that paragraph's break, which keeps
/// its id, and the window's own caret stays after it; nothing in the event moves a caret.
#[test]
fn enter_at_a_paragraphs_start_is_a_paragraph_break_after_the_character_before() {
    let mut ana = Device::new("text-enter", &[DOG, FAR]);
    let (window, shown) = ana.attach_shown();
    let mut mirror = WindowMirror::new(window, &shown);
    let dog = ana.after("dog");
    let far = ana.after("dog\u{2029}");
    let (done, events) = ana.edit_for(window, token("3"), typing(Some(dog), "¶"));
    let applied = mirror.apply(&events);
    let [WindowEvent::Text { cause, operations }] = applied.as_slice() else {
        panic!("one text event: {events:?}");
    };
    assert_eq!(cause, &Some(token("3")));
    let [ShownTextOperation::ParagraphBreak { after, paragraph }] = operations.as_slice() else {
        panic!("a paragraph break: {operations:?}");
    };
    assert_eq!(*after, Some(dog));
    assert_eq!(done.unwrap().caret, Some(WindowCharId::Real(*paragraph)));
    assert_eq!(mirror.text(), format!("{DOG}¶¶{FAR}"));
    let ids = mirror.ids();
    assert_eq!(ids[ids.len() - FAR.len() - 1], far, "Far away keeps its break");
}

#[test]
fn enter_at_the_head_of_the_text_is_a_paragraph_break_after_none() {
    let mut ana = Device::new("text-head", &[DOG]);
    let (window, shown) = ana.attach_shown();
    let mut mirror = WindowMirror::new(window, &shown);
    let (_, events) = ana.edit_for(window, token("4"), typing(None, "¶"));
    let applied = mirror.apply(&events);
    let [WindowEvent::Text { operations, .. }] = applied.as_slice() else {
        panic!("one text event: {events:?}");
    };
    assert!(matches!(
        operations.as_slice(),
        [ShownTextOperation::ParagraphBreak { after: None, .. }]
    ));
    assert_eq!(mirror.text(), format!("¶{DOG}").trim_start_matches('¶'));
    assert_eq!(mirror.ids().len(), DOG.len() + 2);
}

#[test]
fn a_replacement_is_one_text_event_that_deletes_then_inserts() {
    let mut ana = Device::new("text-replace", &[DOG]);
    let (window, shown) = ana.attach_shown();
    let mut mirror = WindowMirror::new(window, &shown);
    let brown = ana.after("brown");
    mirror.apply(&ana.edit_for(window, token("1"), typing(Some(brown), " red")).1);
    let edit = TextEdit {
        after: Some(provisional(1, 1)),
        remove: Some((provisional(1, 2), provisional(1, 4))),
        text: "blue".to_owned(),
    };
    let (_, events) = ana.edit_for(window, token("2"), edit);
    let applied = mirror.apply(&events);
    let [WindowEvent::Text { cause, operations }] = applied.as_slice() else {
        panic!("one text event: {events:?}");
    };
    assert_eq!(cause, &Some(token("2")));
    assert!(matches!(
        operations.as_slice(),
        [ShownTextOperation::Delete { .. }, ShownTextOperation::Insert { after: Some(after), .. }]
            if *after == provisional(1, 1)
    ));
    assert_eq!(mirror.text(), "The quick brown blue fox jumps over the lazy dog");
}

#[test]
fn the_text_shown_now_ends_the_session_and_names_only_real_ids() {
    let mut ana = Device::new("text-shown-now", &[DOG]);
    let (window, shown) = ana.attach_shown();
    let mut mirror = WindowMirror::new(window, &shown);
    let brown = ana.after("brown");
    mirror.apply(&ana.edit_for(window, token("1"), typing(Some(brown), " red")).1);
    let (text, events) = ana.shown_text_now(window);
    let text = text.unwrap();
    assert!(matches!(
        told(&events, window).as_slice(),
        [WindowEvent::Named { session: 1, .. }]
    ));
    mirror.apply(&events);
    let now = WindowMirror::new(window, &text);
    assert_eq!(now.ids(), mirror.ids(), "what it holds, renamed");
    assert!(now.all_real());
    assert_eq!(ana.deadline(), None, "the session ended");
    assert_eq!(texts(&events, window), []);
}

#[test]
fn the_text_shown_now_to_another_window_leaves_the_live_session_as_it_is() {
    let mut ana = Device::new("text-shown-now-other", &[DOG]);
    let (typing_window, _) = ana.attach_shown();
    let (watching, _) = ana.attach_shown();
    let brown = ana.after("brown");
    assert!(
        ana.edit_for(typing_window, token("1"), typing(Some(brown), " red"))
            .0
            .is_ok()
    );
    let (text, events) = ana.shown_text_now(watching);
    let text = text.unwrap();
    assert_eq!(events, []);
    assert_eq!(
        WindowMirror::new(watching, &text).text(),
        DOG,
        "the session's words are not shown to it yet"
    );
    assert!(ana.deadline().is_some(), "the session lives on");
}

#[test]
fn a_typing_window_that_leaves_shows_its_words_to_the_others() {
    let mut ana = Device::new("text-leaves", &[DOG]);
    let (typing_window, shown) = ana.attach_shown();
    let (watching, _) = ana.attach_shown();
    let mut watched = WindowMirror::new(watching, &shown);
    let brown = ana.after("brown");
    assert!(
        ana.edit_for(typing_window, token("1"), typing(Some(brown), " red"))
            .0
            .is_ok()
    );
    let events = ana.detach(typing_window);
    assert_eq!(texts(&events, typing_window), [], "a window that left is sent nothing");
    watched.apply(&events);
    assert_eq!(watched.text(), "The quick brown red fox jumps over the lazy dog");
}

/// A character outside the Basic Multilingual Plane is one character, so one counter, in a text chunk (D3123): the
/// browser, which counts it as two UTF-16 code units, converts at the protocol's edge (Taiga #1051's comment).
#[test]
fn an_emoji_is_one_character_of_a_text_chunk() {
    let mut ana = Device::new("text-emoji", &[DOG]);
    let (window, shown) = ana.attach_shown();
    let mut mirror = WindowMirror::new(window, &shown);
    let dog = ana.after("dog");
    let (done, events) = ana.edit_for(window, token("1"), typing(Some(dog), " 🦊!"));
    assert_eq!(done.unwrap().caret, Some(provisional(1, 3)));
    mirror.apply(&events);
    let ids = mirror.ids();
    assert_eq!(ids[ids.len() - 2..], [provisional(1, 2), provisional(1, 3)]);
    let events = ana.tick(103);
    mirror.apply(&events);
    assert_eq!(mirror.text(), ana.ben_text());
    assert!(mirror.all_real());
}

#[test]
fn a_window_not_attached_is_shown_no_text() {
    let mut ana = Device::new("text-not-attached", &[DOG]);
    let (window, _) = ana.attach_shown();
    ana.detach(window);
    assert_eq!(ana.shown_text_now(window).0, None);
}

/// Whether `mirror` holds what a window attached now is welcomed with: the same ids in the same order.
fn holds_what_is_welcomed(ana: &mut Device, mirror: &WindowMirror) -> bool {
    let (fresh, text) = ana.attach_shown();
    let welcomed = WindowMirror::new(fresh, &text).ids();
    ana.detach(fresh);
    welcomed == mirror.ids()
}

/// Carl's step that deletes the character `character`.
#[expect(clippy::expect_used, reason = "a helper of the tests")]
fn carl_deletes(ana: &Device, character: Dot) -> Step<Primitives> {
    let delete = Primitives(vec![Primitive::Delete {
        sequence: text_key(),
        ranges: vec![DotRange {
            opening: character.opening,
            first: character.counter,
            last: character.counter,
        }],
    }]);
    carl(ana)
        .make(AuthorId(3), ana.now, delete, &AllowAll)
        .expect("a delete is never held")
        .clone()
}

/// Carl's step that puts `text` at the head of the text, before its first break.
#[expect(clippy::expect_used, reason = "a helper of the tests")]
fn carl_types_at_the_head(ana: &Device, text: &str) -> Step<Primitives> {
    let insert = Primitives(vec![Primitive::Insert {
        sequence: text_key(),
        after: None,
        text: text.to_owned(),
    }]);
    carl(ana)
        .make(AuthorId(3), ana.now, insert, &AllowAll)
        .expect("nothing holds the head")
        .clone()
}

/// Characters before the first break in the history belong to its paragraph (D3073): a window holds them right after
/// that break, whether welcomed or told by events, and a break put in at the head or after them lands as it should.
#[test]
fn characters_before_the_first_break_stand_in_its_paragraph_in_every_window() {
    let mut ana = Device::new("text-before-break", &[DOG]);
    let (before, shown) = ana.attach_shown();
    let mut told = WindowMirror::new(before, &shown);
    let step = carl_types_at_the_head(&ana, "x");
    let x = WindowCharId::Real(step.id);
    told.apply(&ana.receive_step(&step));
    assert_eq!(told.text(), format!("x{DOG}"));
    assert!(holds_what_is_welcomed(&mut ana, &told));
    let (typing_window, shown) = ana.attach_shown();
    let mut welcomed = WindowMirror::new(typing_window, &shown);
    assert_eq!(welcomed.ids(), told.ids());
    for (after, token_id) in [(None, "1"), (Some(x), "2")] {
        let events = ana.edit_for(typing_window, token(token_id), typing(after, "¶")).1;
        told.apply(&events);
        welcomed.apply(&events);
        assert_eq!(told.ids(), welcomed.ids());
        assert!(holds_what_is_welcomed(&mut ana, &told), "after a break after {after:?}");
    }
    assert_eq!(
        told.text(),
        format!("x¶¶{DOG}"),
        "the break at the head, x, its break, then the first break"
    );
}

/// A text whose every paragraph break was deleted still shows its characters, in the paragraph of its first break, a
/// tombstone (D3073): to a window attached then, and to one attached before, which keeps that break; a break put in
/// at the head or inside the text lands as it should.
#[test]
fn a_text_with_no_break_left_shows_its_characters_in_the_first_breaks_paragraph() {
    let mut ana = Device::new("text-no-break", &[DOG]);
    let (before, shown) = ana.attach_shown();
    let mut told = WindowMirror::new(before, &shown);
    let first_break = dot(told.ids()[0]);
    assert_eq!(told.apply(&ana.receive_step(&carl_deletes(&ana, first_break))), []);
    assert_eq!(told.text(), DOG);
    assert!(holds_what_is_welcomed(&mut ana, &told));
    let (typing_window, text) = ana.attach_shown();
    assert_eq!(text.paragraphs.len(), 1);
    assert_eq!(text.paragraphs[0].id, first_break, "the paragraph keeps its id");
    let mut welcomed = WindowMirror::new(typing_window, &text);
    let the = ana.after("The");
    for (after, token_id) in [(None, "1"), (Some(the), "2")] {
        let events = ana.edit_for(typing_window, token(token_id), typing(after, "¶")).1;
        told.apply(&events);
        welcomed.apply(&events);
        assert_eq!(told.ids(), welcomed.ids());
        assert!(holds_what_is_welcomed(&mut ana, &told), "after a break after {after:?}");
    }
    assert_eq!(told.text(), "The¶ quick brown fox jumps over the lazy dog");
}

/// A `look` or a tick that ends the session shows its result to the other windows; one inside the session, or with
/// nothing due, sends nothing.
#[test]
fn a_look_or_tick_that_ends_the_session_shows_the_result_and_one_that_does_not_sends_nothing() {
    let mut ana = Device::new("text-look-tick", &[DOG]);
    let (typing_window, shown) = ana.attach_shown();
    let (watching, _) = ana.attach_shown();
    let mut watched = WindowMirror::new(watching, &shown);
    let brown = ana.after("brown");
    assert!(
        ana.edit_for(typing_window, token("1"), typing(Some(brown), " red"))
            .0
            .is_ok()
    );
    assert_eq!(
        ana.look(typing_window, Some(provisional(1, 2))),
        [],
        "inside the session"
    );
    assert_eq!(ana.tick(101), [], "nothing due yet");
    let events = ana.look(typing_window, Some(ana.after("dog")));
    watched.apply(&events);
    assert_eq!(watched.text(), "The quick brown red fox jumps over the lazy dog");
    let fox = ana.after("fox");
    assert!(
        ana.edit_for(typing_window, token("2"), typing(Some(fox), "es"))
            .0
            .is_ok()
    );
    let events = ana.tick(ana.now + 3);
    watched.apply(&events);
    assert_eq!(watched.text(), "The quick brown red foxes jumps over the lazy dog");
}

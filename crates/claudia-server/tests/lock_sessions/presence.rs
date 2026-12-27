//! Presence between the device's own windows (D3107): each window is shown the words the device's other window
//! holds, never its own (D3120), and where the other windows' carets and selections are; the author of a result that
//! waits behind another device's claim is told when it is let through.

use claudia_composes::TextAnchor;
use claudia_core::replication::Dot;
use claudia_server::host::{
    HeldBy, HeldWords, PlaceWindow, ProvisionalId, TextEdit, WindowCharId, WindowEvent, WindowId, WindowPlace,
};

use super::device::{Device, Event};

const DOG: &str = "The quick brown fox jumps over the lazy dog";

/// The presence events among `events` for `window`, in order: its held words and its people.
fn presence(events: &[Event], window: WindowId) -> Vec<WindowEvent> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Window(to, event @ (WindowEvent::Held(_) | WindowEvent::People(_))) if *to == window => {
                Some(event.clone())
            }
            _ => None,
        })
        .collect()
}

/// The dot of the last character of `words` in Ben's text.
#[expect(clippy::panic, reason = "a helper of the tests")]
fn dot(ana: &Device, words: &str) -> Dot {
    let WindowCharId::Real(dot) = ana.after(words) else {
        panic!("a real id");
    };
    dot
}

/// The words around "brown" that the first window's session holds once it typed " red" after "brown", radius 3: the
/// paragraph's break before the stretch, then the stretch from "The" to "over".
fn held_around_brown(ana: &Device, session: u64, window: WindowId) -> HeldWords {
    let the = dot(ana, "T");
    HeldWords {
        holder: HeldBy::OwnWindow { session, window },
        after: Some(Dot {
            counter: the.counter - 1,
            ..the
        }),
        stretch: Some((the, dot(ana, "over"))),
    }
}

/// Ana's device with two windows, the first having typed " red" after "brown"; what typing gave.
fn red_typed(test: &str, paragraphs: &[&str]) -> (Device, WindowId, WindowId, Vec<Event>) {
    let mut ana = Device::new(test, paragraphs);
    let (first, second) = (ana.attach(), ana.attach());
    let brown = ana.after("brown");
    let edit = TextEdit {
        after: Some(brown),
        remove: None,
        text: " red".to_owned(),
    };
    let (done, events) = ana.edit(first, edit);
    assert!(done.is_ok(), "{done:?}");
    (ana, first, second, events)
}

#[test]
fn the_second_window_is_shown_the_words_the_first_holds_and_the_first_no_mark() {
    let (ana, first, second, events) = red_typed("held", &[DOG]);
    assert_eq!(
        presence(&events, second),
        [WindowEvent::Held(vec![held_around_brown(&ana, 1, first)])]
    );
    assert_eq!(
        presence(&events, first),
        [],
        "a window draws no mark for its own lock (D3120)"
    );
}

#[test]
fn typing_on_in_the_held_words_tells_nothing_new() {
    let (mut ana, first, second, _) = red_typed("held-again", &[DOG]);
    let red = WindowCharId::Provisional(ProvisionalId { session: 1, local: 4 });
    let (done, events) = ana.edit(
        first,
        TextEdit {
            after: Some(red),
            remove: None,
            text: "dish".to_owned(),
        },
    );
    assert!(done.is_ok(), "{done:?}");
    assert_eq!(presence(&events, second), [], "the same words are held");
}

#[test]
fn the_mark_goes_once_the_idle_time_has_passed() {
    let (mut ana, first, second, _) = red_typed("held-idle", &[DOG]);
    let events = ana.tick(103);
    assert_eq!(presence(&events, second), [WindowEvent::Held(Vec::new())]);
    assert_eq!(presence(&events, first), []);
}

#[test]
fn taking_the_lock_over_moves_the_mark_to_the_other_window() {
    let (mut ana, first, second, _) = red_typed("held-take-over", &[DOG, "Far away"]);
    let away = ana.after("away");
    let edit = TextEdit {
        after: Some(away),
        remove: None,
        text: "!".to_owned(),
    };
    let (done, events) = ana.edit(second, edit);
    assert!(done.is_ok(), "{done:?}");
    assert_eq!(presence(&events, second), [WindowEvent::Held(Vec::new())]);
    let told = presence(&events, first);
    let [WindowEvent::Held(held)] = told.as_slice() else {
        panic!("the first window is shown the second's words");
    };
    assert_eq!(
        held.iter().map(|held| held.holder.clone()).collect::<Vec<_>>(),
        [HeldBy::OwnWindow {
            session: 2,
            window: second
        }]
    );
    assert_eq!(
        held.first().and_then(|held| held.stretch).map(|(_, last)| last),
        Some(dot(&ana, "away"))
    );
}

#[test]
fn closing_the_window_that_types_ends_the_mark_at_once() {
    let (mut ana, first, second, _) = red_typed("held-closed", &[DOG]);
    let events = ana.detach(first);
    assert_eq!(presence(&events, second), [WindowEvent::Held(Vec::new())]);
}

#[test]
fn a_window_attached_while_another_holds_words_is_welcomed_with_them() {
    let (mut ana, first, _, _) = red_typed("held-welcome", &[DOG]);
    let now = claudia_server::host::HostNow { wall_seconds: ana.now };
    let (attached, output) = ana.host().attach(now).unwrap();
    assert_eq!(attached.welcome.held, [held_around_brown(&ana, 1, first)]);
    assert!(output.windows.is_empty(), "the welcome says it: no event follows");
}

#[test]
fn the_other_windows_are_shown_where_a_windows_caret_and_selection_are() {
    let mut ana = Device::new("people", &[DOG]);
    let (first, second) = (ana.attach(), ana.attach());
    let lazy = dot(&ana, "lazy");
    let events = ana.look(first, Some(WindowCharId::Real(lazy)));
    let at_lazy = WindowPlace {
        window: PlaceWindow::Own(first),
        caret: Some(TextAnchor::After(lazy)),
        selection: None,
    };
    assert_eq!(presence(&events, second), [WindowEvent::People(vec![at_lazy.clone()])]);
    assert_eq!(presence(&events, first), [], "a window is not shown its own caret");
    let (quick, fox) = (dot(&ana, "quick"), dot(&ana, "fox"));
    let events = ana.select(first, Some((WindowCharId::Real(quick), WindowCharId::Real(fox))));
    let selected = WindowPlace {
        selection: Some((quick, fox)),
        ..at_lazy
    };
    assert_eq!(presence(&events, second), [WindowEvent::People(vec![selected])]);
    let events = ana.detach(first);
    assert_eq!(presence(&events, second), [WindowEvent::People(Vec::new())]);
}

#[test]
fn a_caret_at_the_head_of_the_text_is_shown_there() {
    let mut ana = Device::new("people-head", &[DOG]);
    let (first, second) = (ana.attach(), ana.attach());
    let events = ana.look(first, None);
    let place = WindowPlace {
        window: PlaceWindow::Own(first),
        caret: Some(TextAnchor::Start),
        selection: None,
    };
    assert_eq!(presence(&events, second), [WindowEvent::People(vec![place])]);
}

/// A caret in the live session is a provisional id, which never leaves its window (D3120): the others are shown it
/// once `named` gave its dot (D3107: re-resolved as kept ids).
#[test]
fn a_provisional_caret_is_shown_once_its_session_named_it() {
    let (mut ana, first, second, _) = red_typed("people-named", &[DOG]);
    let red = WindowCharId::Provisional(ProvisionalId { session: 1, local: 4 });
    let events = ana.look(first, Some(red));
    assert_eq!(presence(&events, second), [], "not shown while provisional");
    let events = ana.select(first, Some((red, red)));
    assert_eq!(presence(&events, second), []);
    let events = ana.tick(103);
    let d = dot(&ana, "red");
    let place = WindowPlace {
        window: PlaceWindow::Own(first),
        caret: Some(TextAnchor::After(d)),
        selection: Some((d, d)),
    };
    assert!(
        presence(&events, second).contains(&WindowEvent::People(vec![place])),
        "{:?}",
        presence(&events, second)
    );
}

#[test]
fn a_selection_of_an_id_not_found_is_not_shown() {
    let mut ana = Device::new("people-not-found", &[DOG]);
    let (first, second) = (ana.attach(), ana.attach());
    let gone = WindowCharId::Provisional(ProvisionalId { session: 9, local: 1 });
    let events = ana.select(first, Some((gone, gone)));
    assert_eq!(presence(&events, second), []);
    assert_eq!(
        ana.host().selection(first),
        None,
        "an id that names nothing is forgotten"
    );
}

#[test]
fn closing_the_document_host_tells_no_window() {
    let (mut ana, first, _, _) = red_typed("held-close-host", &[DOG]);
    let dog = ana.after("dog");
    ana.select(first, Some((dog, dog)));
    let events = ana.close();
    assert!(
        !events.iter().any(|event| matches!(event, Event::Window(..))),
        "each window is let go: {events:?}"
    );
}

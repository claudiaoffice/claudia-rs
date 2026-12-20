//! A keystroke after one's own words lost a lock race (Taiga #1200, D3120 "A lost lock"): it names a character of
//! the result now pending behind the claim that won, which the window draws, and is refused as held by that claim,
//! never as not found, so that the window takes the keystroke back and says why instead of asking for the whole text
//! again.

use claudia_core::replication::Dot;
use claudia_server::host::{EditRefusal, Holder, TextEdit, WindowCharId, WindowEvent, WindowId};

use super::device::{Device, told};
use super::lost_and_apart::{CARL, DOG, carl_claims_brown};

/// Held by Carl, whose claim won.
const HELD_BY_CARL: EditRefusal = EditRefusal::Locked {
    holder: Holder::Person {
        opening: CARL,
        name: None,
    },
};

/// Ana typed " red" after "brown", her caret after it, when Carl's claim on "brown", which beat hers, reached her
/// device: her session ended, its result waits. Returns her window, her caret as the window holds it, and the dots her
/// session's characters became.
#[expect(clippy::panic, reason = "a helper of the tests")]
fn red_lost(test: &str) -> (Device, WindowId, Option<WindowCharId>, Vec<WindowCharId>) {
    let mut ana = Device::new(test, &[DOG]);
    let window = ana.attach();
    let dog = ana.after("dog");
    ana.type_after(window, Some(dog), "s");
    ana.tick(110);
    let carls = carl_claims_brown(&ana);
    let brown = ana.after("brown");
    let caret = ana.type_after(window, Some(brown), " red");
    let told = told(&ana.receive_lock(&carls), window);
    let [WindowEvent::Named { names, .. }, WindowEvent::Waiting { .. }] = told.as_slice() else {
        panic!("named, then waiting: {told:?}");
    };
    let red = names
        .iter()
        .flat_map(|name| {
            (0..name.count).map(|n| {
                WindowCharId::Real(Dot {
                    counter: name.to.counter + n,
                    ..name.to
                })
            })
        })
        .collect();
    (ana, window, caret, red)
}

fn typed(after: Option<WindowCharId>, text: &str) -> TextEdit {
    TextEdit {
        after,
        remove: None,
        text: text.to_owned(),
    }
}

/// Must not break: #1200. The key risk of losing a lock race: the keystroke after one's own words, already on its
/// way, is refused as not found, and the window drops it unexplained.
#[test]
fn must_not_break_a_keystroke_after_ones_words_that_lost_the_race_is_held_by_the_winner() {
    let (mut ana, window, caret, _) = red_lost("lost-race-key");
    assert!(
        matches!(caret, Some(WindowCharId::Provisional(_))),
        "the keystroke was drawn before the window heard: {caret:?}"
    );
    assert_eq!(ana.edit(window, typed(caret, " blue")).0, Err(HELD_BY_CARL));
}

/// The window renamed its characters: a keystroke after one of them, by its dot, is held by the winner all the same.
#[test]
fn a_keystroke_after_a_pending_character_named_by_its_dot_is_held_by_the_winner() {
    let (mut ana, window, _, red) = red_lost("lost-race-dot");
    assert_eq!(ana.edit(window, typed(red.last().copied(), "!")).0, Err(HELD_BY_CARL));
}

/// Deleting one's own pending words is held by the winner too: they are in no branch's text until the release.
#[test]
fn deleting_ones_pending_words_is_held_by_the_winner() {
    let (mut ana, window, _, red) = red_lost("lost-race-delete");
    let (Some(&first), Some(&last)) = (red.first(), red.last()) else {
        panic!("her session became dots: {red:?}");
    };
    let edit = TextEdit {
        after: None,
        remove: Some((first, last)),
        text: String::new(),
    };
    assert_eq!(ana.edit(window, edit).0, Err(HELD_BY_CARL));
}

/// A character nobody made is still not found.
#[test]
fn a_keystroke_after_a_character_nobody_made_is_not_found() {
    let (mut ana, window, _, red) = red_lost("lost-race-unmade");
    let Some(WindowCharId::Real(last)) = red.last().copied() else {
        panic!("a dot: {red:?}");
    };
    let unmade = WindowCharId::Real(Dot {
        counter: last.counter + 1_000,
        ..last
    });
    assert_eq!(ana.edit(window, typed(Some(unmade), "!")).0, Err(EditRefusal::NotFound));
}

/// Another window of hers typed elsewhere since, so that the device's live session is that window's: her keystroke
/// after her pending words is held by the winner, and takes no lock over.
#[test]
fn a_keystroke_after_ones_pending_words_while_another_window_types_is_held_by_the_winner() {
    let (mut ana, window, _, red) = red_lost("lost-race-other-window");
    let other = ana.attach();
    let dog = ana.after("dogs");
    ana.type_after(other, Some(dog), "!");
    let (refused, events) = ana.edit(window, typed(red.last().copied(), "?"));
    assert_eq!(refused, Err(HELD_BY_CARL));
    assert!(
        !told(&events, other)
            .iter()
            .any(|event| matches!(event, WindowEvent::Named { .. })),
        "the other window's session lives on: {events:?}"
    );
}

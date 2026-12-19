//! Text anchors: a place in a text right after a character, or at its start, read as an offset and back (D3123).

use claudia_composes::TextAnchor;
use claudia_core::replication::{AllowAll, Branch, Dot, PARAGRAPH_BREAK, Replica, Sequence};
use proptest::prelude::*;

use crate::common::{ANA, BEN, FIRST, HER, HIM, body, compose, delete, dot, event, exchange, insert, make, play};

/// What `replica` shows, with `¶` written for a paragraph break.
fn text(replica: &Replica) -> String {
    body(replica).text().replace(PARAGRAPH_BREAK, "¶")
}

#[test]
fn an_anchor_after_a_visible_character_is_the_offset_after_it() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "abc")]);
    assert_eq!(TextAnchor::After(dot(ANA, 3)).offset_in(&body(&ana)), Some(3));
}

#[test]
fn the_start_of_the_text_is_the_offset_zero() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "abc")]);
    assert_eq!(TextAnchor::Start.offset_in(&body(&ana)), Some(0));
}

/// D3123: an anchor after a deleted character stays where its tombstone stands, between the characters around it.
#[test]
fn an_anchor_after_a_deleted_character_stays_where_it_stood() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "abc")]);
    make(&mut ana, HER, vec![delete(ANA, 3, 3)]);
    assert_eq!(TextAnchor::After(dot(ANA, 3)).offset_in(&body(&ana)), Some(2));
}

/// An anchor may reach a replica before the step that inserted its character.
#[test]
fn an_anchor_after_a_character_not_here_has_no_offset() {
    let (ana, _) = compose();
    assert_eq!(TextAnchor::After(dot(BEN, 1)).offset_in(&body(&ana)), None);
}

#[test]
fn an_offset_reads_as_the_anchor_after_the_character_before_it() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "abc")]);
    let text = body(&ana);
    assert_eq!(TextAnchor::at(&text, 0), Some(TextAnchor::Start));
    assert_eq!(TextAnchor::at(&text, 1), Some(TextAnchor::After(FIRST)));
    assert_eq!(TextAnchor::at(&text, 4), Some(TextAnchor::After(dot(ANA, 4))));
    assert_eq!(TextAnchor::at(&text, 5), None);
}

/// D3123: an anchor sticks to the character before it. What someone else types right after that character, at once,
/// comes after the anchor, so a caret is not pushed along by another's typing at the same place.
#[test]
fn what_another_types_right_after_the_anchors_character_comes_after_the_anchor() {
    let (mut ana, mut ben) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "ab")]);
    exchange(&mut ana, &mut ben);
    let caret = TextAnchor::After(dot(ANA, 2));
    make(&mut ben, HIM, vec![insert(Some(dot(ANA, 2)), "xy")]);
    exchange(&mut ana, &mut ben);
    assert_eq!(text(&ana), "¶axyb");
    assert_eq!(caret.offset_in(&body(&ana)), Some(2));
}

/// An anchor after a character deleted and brought back by an undo is right after it again.
#[test]
fn an_anchor_after_a_revived_character_is_after_it_again() {
    let (mut ana, mut ben) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "abc")]);
    exchange(&mut ana, &mut ben);
    make(&mut ana, HER, vec![delete(ANA, 3, 3)]);
    exchange(&mut ana, &mut ben);
    assert_eq!(TextAnchor::After(dot(ANA, 3)).offset_in(&body(&ben)), Some(2));
    assert!(ana.undo(HER, 0, &Branch::Main, &AllowAll).is_ok());
    exchange(&mut ana, &mut ben);
    assert_eq!(TextAnchor::After(dot(ANA, 3)).offset_in(&body(&ben)), Some(3));
}

/// Where each anchor is in `text`, and on which side of it each character of `characters` stands that is visible:
/// before it or not.
fn places(
    text: &Sequence<char>,
    anchors: &[TextAnchor],
    characters: &[Dot],
) -> Vec<(Option<usize>, Vec<Option<bool>>)> {
    anchors
        .iter()
        .map(|anchor| {
            let offset = anchor.offset_in(text);
            let sides = characters
                .iter()
                .map(|&character| {
                    let position = text.position_of(character)?;
                    let visible = text.id_at(position) == Some(character);
                    visible.then_some(position < offset?)
                })
                .collect();
            (offset, sides)
        })
        .collect()
}

proptest! {
    /// Ana and Ben edit one compose at once and exchange their steps now and then (`before`). Then Ana takes an anchor
    /// at every offset of what she shows, and both go on (`after`), deleting the anchors' characters, typing at them
    /// and undoing. After every event, each anchor still has an offset in Ana's text, within it; no character visible
    /// then and now has changed sides; anchors keep their order; and every offset reads back as itself. After a last
    /// exchange, both replicas put every anchor at the same offset.
    #[test]
    fn anchors_stay_between_the_same_characters_while_others_type(
        before in proptest::collection::vec(event(), 0..20),
        after in proptest::collection::vec(event(), 1..20),
    ) {
        let (mut ana, mut ben) = compose();
        for event in &before {
            play(&mut ana, &mut ben, event);
        }
        let start = body(&ana);
        let anchors: Vec<TextAnchor> = (0..=start.len()).filter_map(|offset| TextAnchor::at(&start, offset)).collect();
        prop_assert_eq!(anchors.len(), start.len() + 1);
        let characters: Vec<Dot> = (0..start.len()).filter_map(|position| start.id_at(position)).collect();
        let first = places(&start, &anchors, &characters);
        for event in &after {
            play(&mut ana, &mut ben, event);
            let now = body(&ana);
            let places = places(&now, &anchors, &characters);
            for ((offset, sides), (_, first_sides)) in places.iter().zip(&first) {
                prop_assert!(offset.is_some_and(|offset| offset <= now.len()));
                for (side, first_side) in sides.iter().zip(first_sides) {
                    if let (Some(side), Some(first_side)) = (side, first_side) {
                        prop_assert_eq!(side, first_side, "a character changed sides");
                    }
                }
            }
            let offsets: Vec<Option<usize>> = places.iter().map(|(offset, _)| *offset).collect();
            prop_assert!(offsets.is_sorted(), "anchors changed their order");
            for offset in 0..=now.len() {
                let anchor = TextAnchor::at(&now, offset);
                prop_assert_eq!(anchor.and_then(|anchor| anchor.offset_in(&now)), Some(offset));
            }
        }
        exchange(&mut ana, &mut ben);
        prop_assert_eq!(body(&ana), body(&ben));
        for anchor in &anchors {
            prop_assert_eq!(anchor.offset_in(&body(&ana)), anchor.offset_in(&body(&ben)));
        }
    }
}

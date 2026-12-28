use claudia_core::replication::OpeningId;

use super::*;
use crate::host::{PreviewId, ProvisionalId, Typist};

fn dot(counter: u64) -> Dot {
    Dot {
        opening: OpeningId::from_random(0xa11a),
        counter,
    }
}

/// `text` as a window holds it, `¶` for a paragraph break, each character with the counter of its place, from 0.
fn held(text: &str) -> Vec<ShownChar> {
    let shown = |(character, counter)| ShownChar {
        id: WindowCharId::Real(dot(counter)),
        character: if character == '¶' { PARAGRAPH_BREAK } else { character },
    };
    text.chars().zip(0..).map(shown).collect()
}

fn preview(after: Option<u64>, char_range: Option<(u64, u64)>, text: &str) -> TypingPreview {
    TypingPreview {
        id: PreviewId::Session(1),
        typist: Typist::OwnWindow,
        after: after.map(dot),
        char_range: char_range.map(|(first, last)| (dot(first), dot(last))),
        text: text.to_owned(),
        caret: 0,
    }
}

fn drawn(held: &[ShownChar], previews: &[TypingPreview]) -> Vec<String> {
    let text = as_drawn(held, &previews.iter().collect::<Vec<_>>());
    let words = text.paragraphs().iter().map(|paragraph| paragraph.text().to_owned());
    words.collect()
}

#[test]
fn a_text_is_cut_at_its_breaks() {
    assert_eq!(drawn(&held("¶ab¶¶c"), &[]), ["ab", "", "c"]);
    assert_eq!(drawn(&held("¶"), &[]), [""]);
    assert_eq!(drawn(&held(""), &[]), [""], "a text always has a paragraph");
    assert_eq!(drawn(&held("ab¶c"), &[]), ["abc"], "as every paragraph is read (D3073)");
}

#[test]
fn a_preview_stands_in_place_of_what_it_replaces() {
    let text = held("¶one two¶three");
    assert_eq!(drawn(&text, &[preview(Some(0), Some((1, 3)), "1")]), ["1 two", "three"]);
    assert_eq!(drawn(&text, &[preview(Some(4), Some((5, 7)), "")]), ["one ", "three"]);
    assert_eq!(drawn(&text, &[preview(Some(7), None, "!")]), ["one two!", "three"]);
    assert_eq!(drawn(&text, &[preview(Some(13), None, "!")]), ["one two", "three!"]);
    assert_eq!(drawn(&text, &[preview(None, None, "So, ")]), ["So, one two", "three"]);
    assert_eq!(drawn(&held(""), &[preview(None, None, "x")]), ["x"]);
}

#[test]
fn several_previews_are_all_drawn_also_where_they_overlap() {
    let text = held("¶one two");
    let apart = [preview(Some(4), Some((5, 7)), "2"), preview(Some(0), Some((1, 3)), "1")];
    assert_eq!(drawn(&text, &apart), ["1 2"]);
    // As in a race that is not decided yet: the window draws both.
    let race = [preview(Some(0), Some((1, 5)), "A"), preview(Some(1), Some((2, 3)), "B")];
    assert_eq!(drawn(&text, &race), ["ABwo"]);
}

/// Two who type at one place without replacing anything: both are drawn, in the order the window is sent them.
#[test]
fn previews_at_one_place_keep_their_order() {
    let same = [
        preview(Some(3), None, "x"),
        preview(Some(0), None, "0"),
        preview(Some(3), None, "y"),
    ];
    assert_eq!(drawn(&held("¶one"), &same), ["0onexy"]);
}

#[test]
fn a_preview_of_characters_the_window_does_not_hold_is_not_drawn() {
    let text = held("¶one");
    for unknown in [
        preview(Some(0), Some((1, 9)), "x"),
        preview(Some(0), Some((9, 1)), "x"),
        preview(Some(0), Some((3, 1)), "x"),
        preview(Some(9), None, "x"),
    ] {
        assert_eq!(drawn(&text, &[unknown]), ["one"]);
    }
}

#[test]
fn a_preview_never_joins_paragraphs() {
    assert_eq!(
        drawn(&held("¶ab¶cd"), &[preview(Some(1), Some((2, 4)), "x")]),
        ["ax", "cd"]
    );
}

#[test]
fn words_just_typed_have_provisional_ids_and_are_in_it() {
    let mut text = held("¶Hi");
    text.push(ShownChar {
        id: WindowCharId::Provisional(ProvisionalId { session: 1, local: 1 }),
        character: '!',
    });
    assert_eq!(drawn(&text, &[]), ["Hi!"]);
}

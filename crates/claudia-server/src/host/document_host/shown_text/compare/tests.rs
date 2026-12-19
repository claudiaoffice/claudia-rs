use claudia_core::replication::{Dot, OpeningId};
use proptest::prelude::*;

use super::*;
use crate::host::ProvisionalId;

const A: OpeningId = OpeningId::from_random(0xa);
const B: OpeningId = OpeningId::from_random(0xb);

fn dot(opening: OpeningId, counter: u64) -> Dot {
    Dot { opening, counter }
}

/// The characters of `text`, each of the opening `opening` from the counter `first` on; `¶` is a paragraph break.
fn chars(opening: OpeningId, first: u64, text: &str) -> Vec<ShownChar> {
    text.chars()
        .zip(first..)
        .map(|(character, counter)| ShownChar {
            id: WindowCharId::Real(dot(opening, counter)),
            character: if character == '¶' { PARAGRAPH_BREAK } else { character },
        })
        .collect()
}

fn typed(session: u64, first: u64, text: &str) -> Vec<ShownChar> {
    text.chars()
        .zip(first..)
        .map(|(character, local)| ShownChar {
            id: WindowCharId::Provisional(ProvisionalId { session, local }),
            character,
        })
        .collect()
}

fn joined(parts: &[Vec<ShownChar>]) -> Vec<ShownChar> {
    parts.concat()
}

fn real(opening: OpeningId, counter: u64) -> WindowCharId {
    WindowCharId::Real(dot(opening, counter))
}

#[test]
fn the_same_text_needs_no_operation() {
    let text = chars(A, 1, "¶Hi");
    assert_eq!(compare(&text, &text), []);
}

#[test]
fn characters_typed_go_after_the_character_before_them_as_one_chunk() {
    let held = chars(A, 1, "¶Hi");
    let should = joined(&[chars(A, 1, "¶Hi"), typed(1, 1, "!?")]);
    assert_eq!(
        compare(&held, &should),
        [ShownTextOperation::Insert {
            after: Some(real(A, 3)),
            chunk: ShownChunk {
                first: WindowCharId::Provisional(ProvisionalId { session: 1, local: 1 }),
                text: "!?".to_owned(),
            },
        }]
    );
}

#[test]
fn a_chunk_ends_where_counters_stop_following_and_the_next_goes_after_its_last_character() {
    let held = chars(A, 1, "¶");
    let should = joined(&[chars(A, 1, "¶ab"), chars(B, 1, "c")]);
    assert_eq!(
        compare(&held, &should),
        [
            ShownTextOperation::Insert {
                after: Some(real(A, 1)),
                chunk: ShownChunk {
                    first: real(A, 2),
                    text: "ab".to_owned(),
                },
            },
            ShownTextOperation::Insert {
                after: Some(real(A, 3)),
                chunk: ShownChunk {
                    first: real(B, 1),
                    text: "c".to_owned(),
                },
            },
        ]
    );
}

#[test]
fn a_paragraph_break_is_an_operation_of_its_own_and_the_head_of_the_text_is_after_none() {
    let held = chars(A, 1, "¶Hi");
    let should = joined(&[chars(B, 1, "¶x"), chars(A, 1, "¶Hi")]);
    assert_eq!(
        compare(&held, &should),
        [
            ShownTextOperation::ParagraphBreak {
                after: None,
                paragraph: dot(B, 1),
            },
            ShownTextOperation::Insert {
                after: Some(real(B, 1)),
                chunk: ShownChunk {
                    first: real(B, 2),
                    text: "x".to_owned(),
                },
            },
        ]
    );
}

#[test]
fn characters_gone_are_one_delete_first_with_a_range_for_each_stretch_they_stand_in() {
    let held = chars(A, 1, "¶abcdef");
    let should = joined(&[chars(A, 1, "¶a"), chars(A, 5, "d"), chars(A, 7, "f")]);
    assert_eq!(
        compare(&held, &should),
        [ShownTextOperation::Delete {
            char_ranges: vec![(real(A, 3), real(A, 4)), (real(A, 6), real(A, 6))],
        }]
    );
}

#[test]
fn a_replacement_deletes_before_it_inserts_after_a_character_still_there() {
    let held = joined(&[chars(A, 1, "¶ab"), typed(2, 1, "cd")]);
    let should = joined(&[chars(A, 1, "¶a"), typed(2, 3, "x")]);
    assert_eq!(
        compare(&held, &should),
        [
            ShownTextOperation::Delete {
                char_ranges: vec![(
                    real(A, 3),
                    WindowCharId::Provisional(ProvisionalId { session: 2, local: 2 })
                )],
            },
            ShownTextOperation::Insert {
                after: Some(real(A, 2)),
                chunk: ShownChunk {
                    first: WindowCharId::Provisional(ProvisionalId { session: 2, local: 3 }),
                    text: "x".to_owned(),
                },
            },
        ]
    );
}

#[test]
fn a_character_that_moved_is_taken_out_and_put_back_where_it_stands() {
    let held = joined(&[chars(A, 1, "¶"), chars(B, 1, "x"), chars(A, 2, "y")]);
    let should = joined(&[chars(A, 1, "¶"), chars(A, 2, "y"), chars(B, 1, "x")]);
    assert_eq!(apply(&held, &compare(&held, &should)), should);
}

#[test]
fn of_characters_in_another_order_the_most_that_keep_their_order_stay() {
    let held = joined(&[chars(A, 1, "¶"), chars(B, 1, "x"), chars(A, 2, "abc")]);
    let should = joined(&[chars(A, 1, "¶"), chars(A, 2, "abc"), chars(B, 1, "x")]);
    let operations = compare(&held, &should);
    assert_eq!(
        operations[0],
        ShownTextOperation::Delete {
            char_ranges: vec![(real(B, 1), real(B, 1))],
        },
        "x is put back, not abc"
    );
    assert_eq!(apply(&held, &operations), should);
}

#[test]
fn provisional_ids_join_a_chunk_only_in_one_session_with_following_numbers() {
    let held = chars(A, 1, "¶");
    let should = joined(&[chars(A, 1, "¶"), typed(1, 1, "a"), typed(2, 2, "b"), typed(2, 4, "c")]);
    let chunks: Vec<String> = compare(&held, &should)
        .into_iter()
        .map(|operation| match operation {
            ShownTextOperation::Insert { chunk, .. } => chunk.text,
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(chunks, ["a", "b", "c"]);
}

/// `operations` applied to `held` as a window applies them.
fn apply(held: &[ShownChar], operations: &[ShownTextOperation]) -> Vec<ShownChar> {
    let mut text = held.to_vec();
    let place = |text: &[ShownChar], after: Option<WindowCharId>| {
        after.map_or(0, |after| text.iter().position(|shown| shown.id == after).unwrap() + 1)
    };
    for operation in operations {
        match operation {
            ShownTextOperation::Delete { char_ranges } => {
                for &(from, to) in char_ranges {
                    let first = text.iter().position(|shown| shown.id == from).unwrap();
                    let last = text.iter().position(|shown| shown.id == to).unwrap();
                    assert!(first <= last, "a range runs forward");
                    text.drain(first..=last);
                }
            }
            ShownTextOperation::ParagraphBreak { after, paragraph } => {
                let at = place(&text, *after);
                text.insert(
                    at,
                    ShownChar {
                        id: WindowCharId::Real(*paragraph),
                        character: PARAGRAPH_BREAK,
                    },
                );
            }
            ShownTextOperation::Insert { after, chunk } => {
                let at = place(&text, *after);
                let inserted = chunk.text.chars().zip(0..).map(|(character, k)| ShownChar {
                    id: next(chunk.first, k),
                    character,
                });
                text.splice(at..at, inserted);
            }
        }
    }
    text
}

fn next(first: WindowCharId, k: u64) -> WindowCharId {
    match first {
        WindowCharId::Real(dot) => WindowCharId::Real(Dot {
            opening: dot.opening,
            counter: dot.counter + k,
        }),
        WindowCharId::Provisional(ProvisionalId { session, local }) => WindowCharId::Provisional(ProvisionalId {
            session,
            local: local + k,
        }),
    }
}

/// The pool texts are drawn from: real ids of two openings, provisional ids of two sessions, breaks among them.
fn pool() -> Vec<ShownChar> {
    joined(&[
        chars(A, 1, "¶ab¶cd"),
        typed(2, 1, "xy"),
        chars(B, 1, "ef¶g"),
        typed(1, 1, "hi"),
        chars(A, 7, "jk¶l"),
        typed(2, 3, "z"),
    ])
}

/// A text drawn from the pool in its order, as a sequence keeps its characters: each is in or out.
fn a_text() -> impl Strategy<Value = Vec<ShownChar>> {
    let pool = pool();
    proptest::collection::vec(any::<bool>(), pool.len()).prop_map(move |kept| {
        pool.iter()
            .zip(kept)
            .filter(|(_, kept)| *kept)
            .map(|(shown, _)| *shown)
            .collect()
    })
}

/// A text drawn from the pool in any order: some characters moved, as no text of the cut moves them, so that the
/// comparison is checked where it takes characters out and puts them back.
fn a_text_moved() -> impl Strategy<Value = Vec<ShownChar>> {
    a_text().prop_shuffle()
}

/// A text whose provisional ids of session 1 were renamed, as `named` renames them before the comparison (D3120).
fn a_text_renamed() -> impl Strategy<Value = Vec<ShownChar>> {
    a_text().prop_map(|text| {
        text.into_iter()
            .map(|shown| match shown.id {
                WindowCharId::Provisional(ProvisionalId { session: 1, local }) => ShownChar {
                    id: real(B, 100 + local),
                    character: shown.character,
                },
                _ => shown,
            })
            .collect()
    })
}

proptest! {
    /// Must not break: E18.3. The key risk of the text events (Taiga #1053): a window applying them ends with
    /// something else than what the core says it should show.
    #[test]
    fn must_not_break_a_window_that_applies_the_operations_shows_what_it_should(
        held in a_text(),
        should in a_text(),
    ) {
        prop_assert_eq!(apply(&held, &compare(&held, &should)), should);
    }

    /// Characters in another order, and ids renamed, still end where they should.
    #[test]
    fn a_window_shows_what_it_should_after_moves_and_renames(
        held in prop_oneof![a_text(), a_text_moved(), a_text_renamed()],
        should in prop_oneof![a_text(), a_text_moved(), a_text_renamed()],
    ) {
        prop_assert_eq!(apply(&held, &compare(&held, &should)), should);
    }
}

//! Reading a text as paragraphs, each named by its paragraph break and holding its visible characters as text chunks
//! with their ids (D3045, D3073).

use claudia_composes::{Paragraph, TextChunk, paragraphs};
use claudia_core::replication::{AllowAll, Branch, Dot, PARAGRAPH_BREAK, Primitives, Replica, Sequence};
use proptest::prelude::*;

use crate::common::{ANA, BEN, FIRST, HER, HIM, body, compose, delete, dot, event, exchange, insert, make, play};

fn text_chunk(first: Dot, text: &str) -> TextChunk {
    TextChunk {
        first,
        text: text.to_owned(),
    }
}

#[test]
fn a_text_reads_as_its_paragraphs_each_with_the_characters_after_its_break() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "ab¶cd")]);
    assert_eq!(
        paragraphs(&body(&ana)),
        vec![
            Paragraph {
                id: FIRST,
                chunks: vec![text_chunk(dot(ANA, 2), "ab")],
            },
            Paragraph {
                id: dot(ANA, 4),
                chunks: vec![text_chunk(dot(ANA, 5), "cd")],
            },
        ]
    );
}

fn paragraph(id: Dot, chunks: Vec<TextChunk>) -> Paragraph {
    Paragraph { id, chunks }
}

/// An opening's counters go on from one step to the next, so what it typed in two steps, one after the other, reads
/// as one text chunk.
#[test]
fn two_steps_of_one_opening_one_after_the_other_read_as_one_text_chunk() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "ab")]);
    make(&mut ana, HER, vec![insert(Some(dot(ANA, 3)), "c")]);
    assert_eq!(
        paragraphs(&body(&ana)),
        vec![paragraph(FIRST, vec![text_chunk(dot(ANA, 2), "abc")])]
    );
}

#[test]
fn another_openings_characters_cut_a_text_chunk() {
    let (mut ana, mut ben) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "ab")]);
    exchange(&mut ana, &mut ben);
    make(&mut ben, HIM, vec![insert(Some(dot(ANA, 2)), "x")]);
    assert_eq!(
        paragraphs(&body(&ben)),
        vec![paragraph(
            FIRST,
            vec![
                text_chunk(dot(ANA, 2), "a"),
                text_chunk(dot(BEN, 1), "x"),
                text_chunk(dot(ANA, 3), "b")
            ]
        )]
    );
}

#[test]
fn a_deleted_character_cuts_a_text_chunk() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "abc")]);
    make(&mut ana, HER, vec![delete(ANA, 3, 3)]);
    assert_eq!(
        paragraphs(&body(&ana)),
        vec![paragraph(
            FIRST,
            vec![text_chunk(dot(ANA, 2), "a"), text_chunk(dot(ANA, 4), "c")]
        )]
    );
}

/// Nobody reading the text sees a tombstone, so one between two characters with consecutive dots ends no text chunk.
#[test]
fn a_tombstone_between_consecutive_dots_cuts_no_text_chunk() {
    let (mut ana, mut ben) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "ab")]);
    exchange(&mut ana, &mut ben);
    let x = make(&mut ben, HIM, vec![insert(Some(dot(ANA, 2)), "x")]);
    make(&mut ben, HIM, vec![delete(x.opening, x.counter, x.counter)]);
    assert_eq!(
        paragraphs(&body(&ben)),
        vec![paragraph(FIRST, vec![text_chunk(dot(ANA, 2), "ab")])]
    );
}

/// D3073: an insert at the start of the text goes before the first break; it belongs to the first paragraph and comes
/// first in it. Its counter and that of the character after the break follow each other, but the break stands between
/// them.
#[test]
fn characters_before_the_first_visible_break_come_first_in_its_paragraph() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(None, "x")]);
    make(&mut ana, HER, vec![insert(Some(FIRST), "y")]);
    assert_eq!(
        paragraphs(&body(&ana)),
        vec![paragraph(
            FIRST,
            vec![text_chunk(dot(ANA, 2), "x"), text_chunk(dot(ANA, 3), "y")]
        )]
    );
}

/// D3073: the first break deleted while text after it stands; that text and what stands before it belong to the next
/// visible break, the first.
#[test]
fn a_deleted_first_break_leaves_its_text_to_the_next_visible_one() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "ab¶cd")]);
    make(&mut ana, HER, vec![delete(ANA, 1, 1)]);
    assert_eq!(
        paragraphs(&body(&ana)),
        vec![paragraph(
            dot(ANA, 4),
            vec![text_chunk(dot(ANA, 2), "ab"), text_chunk(dot(ANA, 5), "cd")]
        )]
    );
}

/// D3073: when no break is visible, the text is one paragraph named by the first break of the sequence, a tombstone.
#[test]
fn when_no_break_is_visible_the_text_is_the_first_breaks_paragraph() {
    let (mut ana, mut ben) = compose();
    assert!(ana.undo(HER, 0, &Branch::Main, &AllowAll).is_ok());
    make(&mut ben, HIM, vec![insert(Some(FIRST), "hi")]);
    exchange(&mut ana, &mut ben);
    assert_eq!(
        paragraphs(&body(&ana)),
        vec![paragraph(FIRST, vec![text_chunk(dot(BEN, 1), "hi")])]
    );
}

/// D3073: a text that shows nothing but still holds its breaks, all deleted, is one empty paragraph named by its first
/// break, so that its id and what hangs on it stay.
#[test]
fn a_text_showing_nothing_is_one_empty_paragraph_named_by_its_first_break() {
    let (mut ana, _) = compose();
    assert!(ana.undo(HER, 0, &Branch::Main, &AllowAll).is_ok());
    assert_eq!(paragraphs(&body(&ana)), vec![paragraph(FIRST, vec![])]);
}

#[test]
fn a_text_that_never_held_a_break_has_no_paragraphs() {
    let mut plain = Replica::new(BEN);
    assert!(
        plain
            .create(HIM, 0, Primitives(vec![insert(None, "ab")]), &AllowAll)
            .is_ok()
    );
    assert_eq!(paragraphs(&body(&plain)), vec![]);
}

/// Each visible character but the breaks, as the paragraphs read it: its dot, the character and its paragraph.
fn read(paragraphs: &[Paragraph]) -> Vec<(Dot, char, Dot)> {
    paragraphs
        .iter()
        .flat_map(|paragraph| {
            paragraph.chunks.iter().flat_map(move |chunk| {
                (chunk.first.counter..)
                    .zip(chunk.text.chars())
                    .map(move |(counter, character)| (dot(chunk.first.opening, counter), character, paragraph.id))
            })
        })
        .collect()
}

/// Checks the paragraphs of `text` against the kernel: every visible character but the breaks once, in order, with its
/// dot and the paragraph `Sequence::paragraph_of` names; the paragraphs are the visible breaks; a text chunk ends only
/// where its dots stop following each other or a break stands.
fn check(text: &Sequence<char>) -> Result<(), TestCaseError> {
    let read_paragraphs = paragraphs(text);
    let shown: Vec<(Dot, char)> = text
        .text()
        .chars()
        .enumerate()
        .filter_map(|(position, character)| Some((text.id_at(position)?, character)))
        .collect();
    let characters: Vec<(Dot, char)> = shown.iter().copied().filter(|&(_, c)| c != PARAGRAPH_BREAK).collect();
    let breaks: Vec<Dot> = shown
        .iter()
        .filter(|&&(_, c)| c == PARAGRAPH_BREAK)
        .map(|&(id, _)| id)
        .collect();
    let read = read(&read_paragraphs);
    prop_assert_eq!(&read.iter().map(|&(id, c, _)| (id, c)).collect::<Vec<_>>(), &characters);
    for &(id, _, paragraph) in &read {
        prop_assert_eq!(text.paragraph_of(id), Some(paragraph));
    }
    let ids: Vec<Dot> = read_paragraphs.iter().map(|paragraph| paragraph.id).collect();
    if breaks.is_empty() {
        // A compose always held a break, its creating step's: with none visible, it is one paragraph.
        prop_assert_eq!(ids.len(), 1);
    } else {
        prop_assert_eq!(ids, breaks);
    }
    for paragraph in &read_paragraphs {
        for pair in paragraph.chunks.windows(2) {
            let length = pair[0].text.chars().count();
            let continued = dot(pair[0].first.opening, pair[0].first.counter + length as u64) == pair[1].first;
            let across_break = text.position_of(pair[0].first) < text.position_of(paragraph.id)
                && text.position_of(pair[1].first) > text.position_of(paragraph.id);
            prop_assert!(!continued || across_break, "a text chunk ends without a reason");
        }
    }
    Ok(())
}

proptest! {
    /// Ana and Ben edit one compose at once, deleting and inserting breaks, inserting at the start of the text and
    /// undoing, among them the creating step, and exchange their steps now and then. After every event, each replica
    /// reads its text as the kernel holds it.
    #[test]
    fn any_text_the_kernel_makes_reads_as_its_paragraphs(events in proptest::collection::vec(event(), 1..40)) {
        let (mut ana, mut ben) = compose();
        for event in &events {
            play(&mut ana, &mut ben, event);
            check(&body(&ana))?;
            check(&body(&ben))?;
        }
    }
}

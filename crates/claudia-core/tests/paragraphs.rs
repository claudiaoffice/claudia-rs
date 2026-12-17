//! A character's paragraph (D3045, D3073, Taiga #1027): the paragraph break before it, and the characters that stand
//! before the first visible break, by each way they come there. Every replica gives every character the same
//! paragraph, after any order of delivery.
#![expect(
    clippy::expect_used,
    reason = "the tests, where a step not made is the failure wanted"
)]

use std::collections::BTreeSet;

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, DeviceId, Dot, DotRange, Key, PARAGRAPH_BREAK, Primitive, Primitives, Replica, Sequence,
};
use proptest::prelude::*;

const ANA: DeviceId = DeviceId::from_random(0xa11a);
const BEN: DeviceId = DeviceId::from_random(0xbe11);
const HER: AuthorId = AuthorId(1);
const HIM: AuthorId = AuthorId(2);

/// The first paragraph break of the compose Ana creates: the first dot of her creating step.
const FIRST: Dot = Dot {
    device: ANA,
    counter: 1,
};

fn dot(device: DeviceId, counter: u64) -> Dot {
    Dot { device, counter }
}

fn key() -> Key {
    Key::of_document("body")
}

/// `text` with `¶` written for a paragraph break.
fn with_breaks(text: &str) -> String {
    text.replace('¶', &PARAGRAPH_BREAK.to_string())
}

fn insert(after: Option<Dot>, text: &str) -> Primitive {
    Primitive::Insert {
        sequence: key(),
        after,
        text: with_breaks(text),
    }
}

fn delete(device: DeviceId, first: u64, last: u64) -> Primitive {
    Primitive::Delete {
        sequence: key(),
        ranges: vec![DotRange { device, first, last }],
    }
}

fn make(replica: &mut Replica, author: AuthorId, primitives: Vec<Primitive>) -> Dot {
    replica
        .make(author, 0, Primitives(primitives), &AllowAll)
        .expect("nothing holds what it touches")
        .id
}

/// A compose Ana created, holding its first paragraph break `FIRST`, and Ben's replica of it.
fn compose() -> (Replica, Replica) {
    let mut ana = Replica::new(ANA);
    let created = ana
        .create(HER, 0, Primitives(vec![insert(None, "¶")]), &AllowAll)
        .expect("an empty replica creates a document")
        .clone();
    let mut ben = Replica::new(BEN);
    ben.receive(created, &AllowAll).expect("the store keeps the step");
    (ana, ben)
}

/// Each replica receives every step of the other.
fn exchange(ana: &mut Replica, ben: &mut Replica) {
    for step in ben.history().steps().to_vec() {
        ana.receive(step, &AllowAll).expect("the store keeps the step");
    }
    for step in ana.history().steps().to_vec() {
        ben.receive(step, &AllowAll).expect("the store keeps the step");
    }
}

fn body(replica: &Replica) -> Sequence<char> {
    replica.content().text(&key()).cloned().unwrap_or_default()
}

fn text(replica: &Replica) -> String {
    body(replica).text().replace(PARAGRAPH_BREAK, "¶")
}

fn paragraph(replica: &Replica, of: Dot) -> Option<Dot> {
    body(replica).paragraph_of(of)
}

#[test]
fn a_character_belongs_to_the_paragraph_of_the_break_before_it() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "ab¶cd")]);
    let second = dot(ANA, 4);
    assert_eq!(text(&ana), "¶ab¶cd");
    assert_eq!(paragraph(&ana, FIRST), Some(FIRST));
    assert_eq!(paragraph(&ana, dot(ANA, 3)), Some(FIRST));
    assert_eq!(paragraph(&ana, second), Some(second));
    assert_eq!(paragraph(&ana, dot(ANA, 6)), Some(second));
}

/// D3034: joining deletes the second break; what followed it, and the tombstone itself, belong to the paragraph
/// before.
#[test]
fn after_joining_the_second_paragraphs_characters_belong_to_the_first() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "ab¶cd")]);
    make(&mut ana, HER, vec![delete(ANA, 4, 4)]);
    assert_eq!(text(&ana), "¶abcd");
    assert_eq!(paragraph(&ana, dot(ANA, 5)), Some(FIRST));
    assert_eq!(paragraph(&ana, dot(ANA, 4)), Some(FIRST));
}

#[test]
fn a_deleted_character_belongs_to_the_paragraph_where_it_stands() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "ab¶cd")]);
    make(&mut ana, HER, vec![delete(ANA, 5, 5)]);
    assert_eq!(paragraph(&ana, dot(ANA, 5)), Some(dot(ANA, 4)));
}

#[test]
fn a_character_not_here_and_a_text_without_breaks_have_no_paragraph() {
    let (mut ana, _) = compose();
    assert_eq!(paragraph(&ana, dot(BEN, 1)), None);
    let mut plain = Replica::new(BEN);
    plain
        .create(HIM, 0, Primitives(vec![insert(None, "ab")]), &AllowAll)
        .expect("an empty replica creates a document");
    assert_eq!(paragraph(&plain, dot(BEN, 1)), None);
    make(&mut ana, HER, vec![insert(Some(FIRST), "a")]);
    assert_eq!(paragraph(&ana, dot(ANA, 2)), Some(FIRST));
}

/// The first way: an insert at the head of the text, here Ben's at the same time as Ana types, goes before the first
/// break (D3033: its key is greater). It belongs to the first paragraph, on both replicas.
#[test]
fn characters_inserted_at_the_head_belong_to_the_first_paragraph() {
    let (mut ana, mut ben) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "ab")]);
    let head = make(&mut ben, HIM, vec![insert(None, "x")]);
    exchange(&mut ana, &mut ben);
    assert_eq!(text(&ana), "x¶ab");
    assert_eq!(text(&ben), text(&ana));
    for replica in [&ana, &ben] {
        assert_eq!(paragraph(replica, head), Some(FIRST));
        assert_eq!(paragraph(replica, dot(ANA, 2)), Some(FIRST));
    }
}

/// The second way: the first break is deleted while a paragraph after it stands. Here Ana deletes the first paragraph
/// whole while Ben types into it; what he typed stands before the second break and belongs to its paragraph.
#[test]
fn text_typed_into_a_first_paragraph_deleted_at_once_belongs_to_the_next() {
    let (mut ana, mut ben) = compose();
    let typed = ana.make(HER, 0, Primitives(vec![insert(Some(FIRST), "ab¶cd")]), &AllowAll);
    let typed = typed.expect("nothing holds what it touches").clone();
    ben.receive(typed, &AllowAll).expect("the store keeps the step");
    make(&mut ana, HER, vec![delete(ANA, 1, 3)]);
    let x = make(&mut ben, HIM, vec![insert(Some(dot(ANA, 2)), "x")]);
    exchange(&mut ana, &mut ben);
    assert_eq!(text(&ana), "x¶cd");
    assert_eq!(text(&ben), text(&ana));
    for replica in [&ana, &ben] {
        assert_eq!(paragraph(replica, x), Some(dot(ANA, 4)));
        assert_eq!(paragraph(replica, FIRST), Some(dot(ANA, 4)));
    }
}

/// The third way: the creating step is on its author's undo stack, so undoing it deletes the first break. Here Ana
/// undoes it while Ben types into the first paragraph: no break is visible, and Ben's text belongs to the first break
/// of the sequence, a tombstone, so that the first paragraph's id and what hangs on it stay.
#[test]
fn when_no_break_is_visible_the_text_belongs_to_the_first_break() {
    let (mut ana, mut ben) = compose();
    assert!(ana.undo(HER, 0, &Branch::Main, &AllowAll).is_ok());
    let hi = make(&mut ben, HIM, vec![insert(Some(FIRST), "hi")]);
    exchange(&mut ana, &mut ben);
    assert_eq!(text(&ana), "hi");
    assert_eq!(text(&ben), text(&ana));
    for replica in [&ana, &ben] {
        assert_eq!(paragraph(replica, hi), Some(FIRST));
        assert_eq!(paragraph(replica, FIRST), Some(FIRST));
    }
}

/// Enter at the very start of the first paragraph, its new break put before the first (at the head): the new empty
/// paragraph comes first and the text keeps its paragraph's id, so its style. Put after the first break instead, the
/// text would move to the new break's paragraph.
#[test]
fn enter_at_the_start_with_the_new_break_before_the_first_keeps_the_texts_paragraph() {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "ab")]);
    let enter = make(&mut ana, HER, vec![insert(None, "¶")]);
    assert_eq!(text(&ana), "¶¶ab");
    assert_eq!(body(&ana).id_at(0), Some(enter));
    assert_eq!(paragraph(&ana, enter), Some(enter));
    assert_eq!(paragraph(&ana, dot(ANA, 2)), Some(FIRST));
}

/// One event of the property: a device edits what it shows, or the two replicas exchange their steps.
#[derive(Debug, Clone)]
enum Event {
    /// Ana (`by_ana`) or Ben deletes up to `length` visible characters from `position` and types `typed` there, at
    /// the head when there is nothing before (the first way).
    Edit {
        by_ana: bool,
        position: usize,
        length: usize,
        typed: String,
    },
    Exchange,
}

fn event() -> impl Strategy<Value = Event> {
    prop_oneof![
        6 => (any::<bool>(), any::<usize>(), 0..3_usize, "[ab¶]{0,3}")
            .prop_map(|(by_ana, position, length, typed)| Event::Edit { by_ana, position, length, typed }),
        1 => Just(Event::Exchange),
    ]
}

/// What an edit lowers into on `replica`, as the convergence harness lowers it: positions read from what it shows.
fn lower(replica: &Replica, position: usize, length: usize, typed: &str) -> Vec<Primitive> {
    let shown = body(replica);
    let position = position % (shown.len() + 1);
    let after = position.checked_sub(1).and_then(|before| shown.id_at(before));
    let ranges: Vec<DotRange> = (position..(position + length).min(shown.len()))
        .filter_map(|at| shown.id_at(at))
        .map(|id| DotRange {
            device: id.device,
            first: id.counter,
            last: id.counter,
        })
        .collect();
    vec![
        Primitive::Delete {
            sequence: key(),
            ranges,
        },
        insert(after, typed),
    ]
}

/// The paragraph D3073 gives `of` in `sequence`, read from positions alone: the nearest visible break at or before
/// it, else the first visible one. `None` when no break is visible.
fn by_positions(sequence: &Sequence<char>, of: Dot) -> Option<Dot> {
    let position = sequence.position_of(of)?;
    let shown = sequence.id_at(position) == Some(of);
    let breaks: Vec<(usize, Dot)> = sequence
        .text()
        .chars()
        .enumerate()
        .filter(|&(_, character)| character == PARAGRAPH_BREAK)
        .filter_map(|(at, _)| Some((at, sequence.id_at(at)?)))
        .collect();
    let end = if shown { position + 1 } else { position };
    let before = breaks.iter().rev().find(|&&(at, _)| at < end);
    before.or(breaks.first()).map(|&(_, id)| id)
}

proptest! {
    /// Ana and Ben edit one compose at once, inserting at its head and deleting its breaks among other edits, and
    /// exchange their steps now and then. After a last exchange both ways, every character has the same paragraph on
    /// both replicas: the visible break D3073 names, or, when none is visible, one break of the sequence for all.
    #[test]
    fn every_character_has_one_paragraph_on_both_replicas(events in proptest::collection::vec(event(), 1..40)) {
        let (mut ana, mut ben) = compose();
        let mut made = BTreeSet::from([FIRST]);
        let mut breaks = BTreeSet::from([FIRST]);
        for event in events {
            match event {
                Event::Exchange => exchange(&mut ana, &mut ben),
                Event::Edit { by_ana, position, length, typed } => {
                    let (replica, author) = if by_ana { (&mut ana, HER) } else { (&mut ben, HIM) };
                    let id = make(replica, author, lower(replica, position, length, &typed));
                    for (typed, character) in (id.counter..).zip(typed.chars()) {
                        made.insert(dot(id.device, typed));
                        if character == '¶' {
                            breaks.insert(dot(id.device, typed));
                        }
                    }
                }
            }
        }
        exchange(&mut ana, &mut ben);
        prop_assert_eq!(body(&ana), body(&ben));
        let paragraphs: BTreeSet<Option<Dot>> = made.iter().map(|&id| paragraph(&ana, id)).collect();
        for &id in &made {
            prop_assert_eq!(paragraph(&ana, id), paragraph(&ben, id));
            if let Some(expected) = by_positions(&body(&ana), id) {
                prop_assert_eq!(paragraph(&ana, id), Some(expected));
            } else {
                prop_assert!(paragraph(&ana, id).is_some_and(|paragraph| breaks.contains(&paragraph)));
                prop_assert_eq!(paragraphs.len(), 1);
            }
        }
    }
}

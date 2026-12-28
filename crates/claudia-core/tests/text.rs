//! A replica's text, case by case: steps lowered into inserts and deletes, applied where made and where received,
//! and paragraphs as breaks in the text; and D3033's property that words typed at one place at once never
//! interleave. That replicas end with the same text is the convergence harness's (`tests/convergence`).

mod document;

use claudia_core::replication::{
    AllowAll, AuthorId, Dot, DotRange, Key, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica, Rights,
    Sequence, Step,
};
use proptest::prelude::*;

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
const AUTHOR: AuthorId = AuthorId(7);

/// The key of the text the tests type in.
fn key() -> Key {
    Key::of_document("body")
}

/// The text of `replica`, empty if nothing was ever typed.
fn body(replica: &Replica) -> Sequence<char> {
    replica.content().text(&key()).cloned().unwrap_or_default()
}

fn dot(opening: OpeningId, counter: u64) -> Dot {
    Dot { opening, counter }
}

fn insert(after: Option<Dot>, text: &str) -> Primitive {
    Primitive::Insert {
        sequence: key(),
        after,
        text: text.to_owned(),
    }
}

fn delete(opening: OpeningId, first: u64, last: u64) -> Primitive {
    Primitive::Delete {
        sequence: key(),
        ranges: vec![DotRange { opening, first, last }],
    }
}

#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn make(replica: &mut Replica, primitives: Vec<Primitive>) -> Step<Primitives> {
    let step = replica
        .make(AUTHOR, 1_700_000_000, Primitives(primitives), &AllowAll)
        .expect("nothing holds what it touches");
    step.clone()
}

/// A replica on Ana's device with "hello" typed in one step.
fn hello() -> Replica {
    let mut ana = document::replica(ANA);
    make(&mut ana, vec![insert(None, "hello")]);
    ana
}

#[test]
fn the_inserts_of_a_step_take_its_dots_one_after_the_other() {
    let mut ana = document::replica(ANA);
    let step = make(&mut ana, vec![insert(None, "ab"), insert(Some(dot(ANA, 2)), "c")]);
    assert_eq!(step.last(), dot(ANA, 3));
    assert_eq!(body(&ana).text(), "abc");
    assert_eq!(body(&ana).id_at(2), Some(dot(ANA, 3)));
}

#[test]
fn a_step_that_only_deletes_uses_one_dot() {
    let mut ana = hello();
    let step = make(&mut ana, vec![delete(ANA, 2, 3)]);
    assert_eq!(step.id, dot(ANA, 6));
    assert_eq!(step.last(), dot(ANA, 6));
    assert_eq!(body(&ana).text(), "hlo");
}

#[test]
fn replacing_a_selection_is_one_step_that_deletes_and_inserts() {
    let mut ana = hello();
    make(&mut ana, vec![delete(ANA, 2, 5), insert(Some(dot(ANA, 1)), "i")]);
    assert_eq!(body(&ana).text(), "hi");
    assert_eq!(body(&ana).id_at(1), Some(dot(ANA, 6)));
}

#[test]
fn a_received_step_is_applied_and_its_characters_keep_their_dots() {
    let mut ana = hello();
    let typed = make(&mut ana, vec![insert(Some(dot(ANA, 5)), "!")]);
    let mut ben = document::replica(BEN);
    assert_eq!(ben.receive(typed, &AllowAll), Ok(Vec::<Dot>::new()));
    for step in ana.history().steps() {
        ben.receive(step.clone(), &AllowAll);
    }
    assert_eq!(body(&ben), body(&ana));
    assert_eq!(body(&ben).text(), "hello!");
    assert_eq!(body(&ben).position_of(dot(ANA, 6)), Some(5));
}

/// Refuses every step that deletes.
struct RefuseDeletes;

impl Rights<Primitives> for RefuseDeletes {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        !step
            .payload
            .0
            .iter()
            .any(|primitive| matches!(primitive, Primitive::Delete { .. }))
    }

    fn allows_lock(&self, _entry: &claudia_core::replication::LockEntry) -> bool {
        true
    }
}

#[test]
fn a_refused_step_changes_the_text_nowhere_also_where_it_was_made() {
    let mut ana = hello();
    let refused = ana
        .make(AUTHOR, 0, Primitives(vec![delete(ANA, 1, 5)]), &RefuseDeletes)
        .expect("nothing holds what it touches");
    let refused = refused.clone();
    assert_eq!(body(&ana).text(), "hello");
    let mut ben = document::replica(BEN);
    for step in ana.history().steps() {
        ben.receive(step.clone(), &RefuseDeletes);
    }
    assert!(ben.history().is_refused(refused.id));
    assert_eq!(body(&ben), body(&ana));
}

#[test]
fn enter_inserts_a_paragraph_break_whose_dot_is_the_new_paragraph() {
    let mut ana = document::replica(ANA);
    make(&mut ana, vec![insert(None, &format!("{PARAGRAPH_BREAK}onetwo"))]);
    let enter = make(&mut ana, vec![insert(Some(dot(ANA, 4)), &PARAGRAPH_BREAK.to_string())]);
    assert_eq!(body(&ana).text(), format!("{PARAGRAPH_BREAK}one{PARAGRAPH_BREAK}two"));
    assert_eq!(body(&ana).id_at(4), Some(enter.id));
}

/// D3034: joining two paragraphs deletes the second one's break, which stays as a tombstone, so that the
/// paragraph's id is still known and what is keyed to it keeps its place.
#[test]
fn joining_paragraphs_deletes_a_break_and_keeps_it_as_a_tombstone() {
    let mut ana = document::replica(ANA);
    make(
        &mut ana,
        vec![insert(None, &format!("{PARAGRAPH_BREAK}one{PARAGRAPH_BREAK}two"))],
    );
    let second = dot(ANA, 5);
    make(&mut ana, vec![delete(ANA, 5, 5)]);
    assert_eq!(body(&ana).text(), format!("{PARAGRAPH_BREAK}onetwo"));
    assert!(body(&ana).contains(second));
    assert_eq!(body(&ana).position_of(second), Some(4));
}

#[test]
fn a_paragraph_split_by_one_device_while_another_types_in_it_keeps_both() {
    let mut ana = document::replica(ANA);
    make(&mut ana, vec![insert(None, &format!("{PARAGRAPH_BREAK}onetwo"))]);
    let mut ben = document::replica(BEN);
    ben.receive(ana.history().steps()[1].clone(), &AllowAll);
    let enter = make(&mut ana, vec![insert(Some(dot(ANA, 4)), &PARAGRAPH_BREAK.to_string())]);
    let typed = make(&mut ben, vec![insert(Some(dot(ANA, 7)), "!")]);
    ana.receive(typed, &AllowAll);
    ben.receive(enter, &AllowAll);
    assert_eq!(body(&ana), body(&ben));
    assert_eq!(body(&ana).text(), format!("{PARAGRAPH_BREAK}one{PARAGRAPH_BREAK}two!"));
}

/// P2P design, decision 18: the words of a table box are a text of their own, edited by characters, so two people
/// can write in one box at once and both words stay.
#[test]
fn two_people_typing_in_one_box_at_once_keep_both_words() {
    let words = Key::of(dot(ANA, 1), "words");
    let typing = |after, text: &str| Primitive::Insert {
        sequence: words.clone(),
        after,
        text: text.to_owned(),
    };
    let mut ana = document::replica(ANA);
    let box_text = make(&mut ana, vec![typing(None, "[]")]);
    let mut ben = document::replica(BEN);
    let Ok(_) = ben.receive(box_text, &AllowAll);
    let from_ana = make(&mut ana, vec![typing(Some(dot(ANA, 1)), "ana")]);
    let from_ben = make(&mut ben, vec![typing(Some(dot(ANA, 1)), "ben")]);
    let Ok(_) = ana.receive(from_ben, &AllowAll);
    let Ok(_) = ben.receive(from_ana, &AllowAll);
    let text = |replica: &Replica| replica.content().text(&words).map(Sequence::text);
    assert_eq!(text(&ana), Some("[benana]".to_owned()));
    assert_eq!(text(&ben), text(&ana));
}

/// `items` in an order drawn from `order`, with every third one also a second time.
fn deal<T: Clone>(items: &[T], order: &[usize]) -> Vec<T> {
    let mut dealt: Vec<T> = items.to_vec();
    dealt.extend(items.iter().step_by(3).cloned());
    for index in (1..dealt.len()).rev() {
        dealt.swap(index, order[index % order.len()] % (index + 1));
    }
    dealt
}

/// Types `keys` characters after the first character of `replica`'s text, each a step after the one before.
/// Returns their dots.
fn type_word(replica: &mut Replica, keys: usize) -> Vec<Dot> {
    let mut after = body(replica).id_at(0);
    let mut word = Vec::new();
    for _ in 0..keys {
        let id = make(replica, vec![insert(after, "k")]).id;
        word.push(id);
        after = Some(id);
    }
    word
}

proptest! {
    /// D3033: two devices type a word each, a keystroke per step, at one place without seeing each other; after any
    /// order of delivery each word stands whole. Ben may have made other steps before, so either may win the place.
    #[test]
    fn words_typed_at_one_place_at_once_never_interleave(
        ana_keys in 1..6_usize,
        ben_keys in 1..6_usize,
        ben_before in 0..3_usize,
        order in proptest::collection::vec(any::<usize>(), 64),
    ) {
        let mut ana = document::replica(ANA);
        let mut ben = document::replica(BEN);
        let xy = make(&mut ana, vec![insert(None, "xy")]);
        let Ok(_) = ben.receive(xy, &AllowAll);
        for _ in 0..ben_before {
            let end = body(&ben).id_at(body(&ben).len() - 1);
            make(&mut ben, vec![insert(end, "z")]);
        }
        let ana_word = type_word(&mut ana, ana_keys);
        let ben_word = type_word(&mut ben, ben_keys);
        for step in deal(ben.history().steps(), &order) {
            let Ok(_) = ana.receive(step, &AllowAll);
        }
        for step in deal(ana.history().steps(), &order) {
            let Ok(_) = ben.receive(step, &AllowAll);
        }
        prop_assert_eq!(body(&ana), body(&ben));
        for word in [ana_word, ben_word] {
            let positions: Vec<usize> = word.iter().filter_map(|&dot| body(&ana).position_of(dot)).collect();
            let whole: Vec<usize> = (positions[0]..positions[0] + word.len()).collect();
            prop_assert_eq!(positions, whole);
        }
    }
}

/// Every element of a text, in order, tombstones included: what a reader needs to name a paragraph by a deleted break
/// (D3073).
#[test]
fn a_texts_elements_are_read_in_order_with_its_tombstones_not_visible() {
    let mut ana = hello();
    let ids: Vec<Dot> = (0..5).filter_map(|position| body(&ana).id_at(position)).collect();
    make(
        &mut ana,
        vec![Primitive::Delete {
            sequence: key(),
            ranges: vec![DotRange::of(ids[1])],
        }],
    );
    let text = body(&ana);
    let elements: Vec<(Dot, char, bool)> = text
        .elements()
        .map(|element| (element.dot, *element.value, element.is_visible()))
        .collect();
    let expected: Vec<(Dot, char, bool)> = ids
        .iter()
        .zip("hello".chars())
        .enumerate()
        .map(|(at, (&id, character))| (id, character, at != 1))
        .collect();
    assert_eq!(elements, expected);
}

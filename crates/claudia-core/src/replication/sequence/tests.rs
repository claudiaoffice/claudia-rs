//! The sequence on its own: the spike's cases, and the tree against a plain list through random edits.

use std::collections::BTreeMap;

use proptest::prelude::*;

use super::Sequence;
use super::tree::check::depth_bound;
use super::tree::{MAX_CHILDREN, MAX_STEP_CHUNKS};
use crate::replication::{Dot, DotRange, OpeningId};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
const CEM: OpeningId = OpeningId::from_random(0xce11);

fn dot(opening: OpeningId, counter: u64) -> Dot {
    Dot { opening, counter }
}

fn chars(text: &str) -> Vec<char> {
    text.chars().collect()
}

fn insert(sequence: &mut Sequence<char>, after: Option<Dot>, first: Dot, lamport: u64, text: &str) {
    sequence.insert(after, first, lamport, &chars(text));
    sequence.tree.check();
}

/// The step that deletes in most tests.
const DELETER: Dot = Dot {
    opening: CEM,
    counter: 100,
};

fn delete(sequence: &mut Sequence<char>, opening: OpeningId, first: u64, last: u64) {
    sequence.delete(DotRange { opening, first, last }, DELETER);
    sequence.tree.check();
}

fn delete_by(sequence: &mut Sequence<char>, by: Dot, opening: OpeningId, first: u64, last: u64) {
    sequence.delete(DotRange { opening, first, last }, by);
    sequence.tree.check();
}

fn revive(sequence: &mut Sequence<char>, of: Dot, opening: OpeningId, first: u64, last: u64) {
    sequence.revive(DotRange { opening, first, last }, of);
    sequence.tree.check();
}

/// "hello" by Ana, one step.
fn hello() -> Sequence<char> {
    let mut sequence = Sequence::<char>::default();
    insert(&mut sequence, None, dot(ANA, 1), 1, "hello");
    sequence
}

#[test]
fn a_character_is_told_by_its_dot_also_once_deleted() {
    let mut text = Sequence::default();
    insert(&mut text, None, dot(ANA, 1), 1, "hello");
    delete(&mut text, ANA, 2, 3);
    let told: Vec<_> = (1..=6).map(|counter| text.character(dot(ANA, counter))).collect();
    assert_eq!(told, [Some('h'), Some('e'), Some('l'), Some('l'), Some('o'), None]);
}

#[test]
fn a_leaf_is_split_only_when_more_step_chunks_than_it_holds_come() {
    let mut sequence = Sequence::<char>::default();
    let mut lamport = 0;
    while sequence.tree.step_chunk_count() < MAX_STEP_CHUNKS {
        lamport += 1;
        insert(&mut sequence, None, dot(ANA, lamport), lamport, "x");
    }
    assert_eq!(sequence.tree.depth(), 1);
    insert(&mut sequence, None, dot(ANA, lamport + 1), lamport + 1, "x");
    assert_eq!(sequence.tree.depth(), 2);
}

/// A full leaf gives its back half to a new leaf, so typing at the end leaves every leaf behind it half full: two
/// levels hold as many keystrokes as `MAX_CHILDREN` half-full leaves do. A leaf that gave away all but one step chunk
/// would leave the new leaf full, open another leaf on every keystroke after, and need a third level long before.
#[test]
fn a_full_leaf_splits_in_halves_so_typing_at_the_end_fills_two_levels() {
    let keystrokes = MAX_CHILDREN * MAX_STEP_CHUNKS / 2;
    let mut sequence = Sequence::<char>::default();
    insert(&mut sequence, None, dot(ANA, 1), 1, "x");
    for counter in 2..=u64::try_from(keystrokes).unwrap() {
        let last = dot(ANA, counter - 1);
        insert(&mut sequence, Some(last), dot(ANA, counter), counter, "x");
    }
    assert_eq!(sequence.tree.step_chunk_count(), keystrokes);
    assert_eq!(sequence.tree.depth(), 2);
}

#[test]
fn the_characters_of_one_insert_are_one_step_chunk() {
    let sequence = hello();
    assert_eq!(sequence.text(), "hello");
    assert_eq!(sequence.tree.step_chunk_count(), 1);
}

#[test]
fn two_inserts_of_one_step_one_after_the_other_join_into_one_step_chunk() {
    let mut sequence = Sequence::<char>::default();
    insert(&mut sequence, None, dot(ANA, 1), 1, "he");
    insert(&mut sequence, Some(dot(ANA, 2)), dot(ANA, 3), 1, "llo");
    assert_eq!(sequence.text(), "hello");
    assert_eq!(sequence.tree.step_chunk_count(), 1);
}

#[test]
fn keystrokes_of_separate_steps_stay_separate_step_chunks() {
    let mut sequence = Sequence::<char>::default();
    insert(&mut sequence, None, dot(ANA, 1), 1, "h");
    insert(&mut sequence, Some(dot(ANA, 1)), dot(ANA, 2), 2, "i");
    assert_eq!(sequence.text(), "hi");
    assert_eq!(sequence.tree.step_chunk_count(), 2);
}

#[test]
fn typing_into_the_middle_of_a_step_chunk_splits_it_in_three() {
    let mut sequence = hello();
    insert(&mut sequence, Some(dot(ANA, 2)), dot(BEN, 1), 2, "X");
    assert_eq!(sequence.text(), "heXllo");
    assert_eq!(sequence.tree.step_chunk_count(), 3);
}

#[test]
fn deleting_a_word_letter_by_letter_leaves_one_tombstone_step_chunk() {
    let mut sequence = hello();
    for counter in [2, 4, 3] {
        delete(&mut sequence, ANA, counter, counter);
    }
    assert_eq!(sequence.text(), "ho");
    assert_eq!(sequence.tree.step_chunk_count(), 3);
}

#[test]
fn a_range_deletes_across_step_chunks_and_passes_over_dots_not_here() {
    let mut sequence = hello();
    insert(&mut sequence, Some(dot(ANA, 2)), dot(BEN, 1), 2, "XY");
    insert(&mut sequence, Some(dot(ANA, 4)), dot(ANA, 9), 3, "Z");
    assert_eq!(sequence.text(), "heXYllZo");
    delete(&mut sequence, ANA, 2, 12);
    assert_eq!(sequence.text(), "hXY");
    delete(&mut sequence, BEN, 0, u64::MAX);
    assert_eq!(sequence.text(), "h");
}

#[test]
fn deleting_twice_changes_nothing() {
    let mut once = hello();
    delete(&mut once, ANA, 2, 3);
    let mut twice = once.clone();
    delete(&mut twice, ANA, 1, 3);
    delete(&mut once, ANA, 1, 1);
    assert_eq!(once, twice);
    assert_eq!(twice.text(), "lo");
}

#[test]
fn a_range_ending_at_the_greatest_counter_ends_there() {
    let mut sequence = Sequence::<char>::default();
    insert(&mut sequence, None, dot(ANA, u64::MAX - 1), 1, "ab");
    delete(&mut sequence, ANA, u64::MAX, u64::MAX);
    assert_eq!(sequence.text(), "a");
    insert(&mut sequence, None, dot(BEN, u64::MAX), 1, "xy");
    assert_eq!(sequence.text(), "a");
}

#[test]
fn a_deleted_character_still_anchors_inserts() {
    let mut sequence = Sequence::<char>::default();
    insert(&mut sequence, None, dot(ANA, 1), 1, "x");
    delete(&mut sequence, ANA, 1, 1);
    insert(&mut sequence, Some(dot(ANA, 1)), dot(BEN, 1), 2, "y");
    assert_eq!(sequence.text(), "y");
    assert!(sequence.contains(dot(ANA, 1)));
    assert_eq!(sequence.position_of(dot(ANA, 1)), Some(0));
}

#[test]
fn an_insert_after_a_character_not_here_or_with_dots_taken_changes_nothing() {
    let mut sequence = hello();
    insert(&mut sequence, Some(dot(CEM, 9)), dot(BEN, 1), 2, "x");
    insert(&mut sequence, None, dot(ANA, 5), 2, "x");
    insert(&mut sequence, None, dot(ANA, 0), 2, "xy");
    insert(&mut sequence, None, dot(BEN, 1), 2, "");
    assert_eq!(sequence, hello());
    assert!(!sequence.contains(dot(BEN, 1)));
}

#[test]
fn concurrent_inserts_at_one_place_are_ordered_alike_in_either_order() {
    let mut one = Sequence::<char>::default();
    let mut two = Sequence::<char>::default();
    insert(&mut one, None, dot(ANA, 1), 1, "A");
    insert(&mut one, None, dot(BEN, 1), 1, "B");
    insert(&mut two, None, dot(BEN, 1), 1, "B");
    insert(&mut two, None, dot(ANA, 1), 1, "A");
    assert_eq!(one, two);
    assert_eq!(one.text(), "BA");
}

/// The spike's worked example: Ana types X after "a" while Ben types Y and then Z after "a". Both end with "aYZXb".
#[test]
fn the_worked_example_of_the_spike() {
    let base = |sequence: &mut Sequence<char>| {
        insert(sequence, None, dot(ANA, 1), 1, "a");
        insert(sequence, Some(dot(ANA, 1)), dot(ANA, 2), 2, "b");
    };
    let x = |sequence: &mut Sequence<char>| insert(sequence, Some(dot(ANA, 1)), dot(ANA, 3), 3, "X");
    let y = |sequence: &mut Sequence<char>| insert(sequence, Some(dot(ANA, 1)), dot(BEN, 1), 3, "Y");
    let z = |sequence: &mut Sequence<char>| insert(sequence, Some(dot(BEN, 1)), dot(BEN, 2), 4, "Z");
    let mut ana = Sequence::<char>::default();
    base(&mut ana);
    x(&mut ana);
    y(&mut ana);
    assert_eq!(ana.text(), "aYXb");
    z(&mut ana);
    let mut ben = Sequence::<char>::default();
    base(&mut ben);
    y(&mut ben);
    z(&mut ben);
    assert_eq!(ben.text(), "aYZb");
    x(&mut ben);
    assert_eq!(ana.text(), "aYZXb");
    assert_eq!(ana, ben);
}

#[test]
fn positions_and_dots_answer_each_other() {
    let mut sequence = hello();
    insert(&mut sequence, Some(dot(ANA, 2)), dot(BEN, 1), 2, "XY");
    delete(&mut sequence, ANA, 4, 4);
    assert_eq!(sequence.text(), "heXYlo");
    assert_eq!(sequence.len(), 6);
    assert!(!sequence.is_empty());
    assert_eq!(sequence.id_at(3), Some(dot(BEN, 2)));
    assert_eq!(sequence.id_at(5), Some(dot(ANA, 5)));
    assert_eq!(sequence.id_at(6), None);
    assert_eq!(sequence.position_of(dot(BEN, 2)), Some(3));
    assert_eq!(sequence.position_of(dot(ANA, 4)), Some(5));
    assert_eq!(sequence.position_of(dot(CEM, 1)), None);
    assert!(Sequence::<char>::default().is_empty());
}

#[test]
fn sequences_cut_into_different_step_chunks_are_equal_when_their_characters_are() {
    let mut joined = Sequence::<char>::default();
    insert(&mut joined, None, dot(ANA, 1), 1, "ab");
    let mut cut = joined.clone();
    cut.tree.split_step_chunk((0, 0), 1);
    assert_eq!(cut.tree.step_chunk_count(), 2);
    assert_eq!(joined, cut);
    delete(&mut cut, ANA, 1, 1);
    assert_ne!(joined, cut);
}

#[test]
fn a_character_deleted_twice_is_visible_again_only_when_both_deletes_are_revived() {
    let mut sequence = hello();
    let (ana, ben) = (dot(ANA, 10), dot(BEN, 10));
    delete_by(&mut sequence, ana, ANA, 2, 4);
    delete_by(&mut sequence, ben, ANA, 3, 3);
    assert_eq!(sequence.text(), "ho");
    revive(&mut sequence, ana, ANA, 2, 4);
    assert_eq!(sequence.text(), "helo");
    revive(&mut sequence, ben, ANA, 3, 3);
    assert_eq!(sequence.text(), "hello");
}

#[test]
fn reviving_a_delete_that_did_not_delete_a_character_changes_nothing_visible() {
    let mut sequence = hello();
    delete_by(&mut sequence, dot(BEN, 10), ANA, 1, 1);
    revive(&mut sequence, dot(ANA, 10), ANA, 1, 5);
    assert_eq!(sequence.text(), "ello");
}

#[test]
fn a_revive_that_comes_before_its_delete_still_wins() {
    let mut in_order = hello();
    let mut out_of_order = hello();
    delete_by(&mut in_order, dot(BEN, 10), ANA, 2, 3);
    revive(&mut in_order, dot(BEN, 10), ANA, 2, 3);
    revive(&mut out_of_order, dot(BEN, 10), ANA, 2, 3);
    delete_by(&mut out_of_order, dot(BEN, 10), ANA, 2, 3);
    assert_eq!(in_order, out_of_order);
    assert_eq!(out_of_order.text(), "hello");
}

#[test]
fn a_delete_after_its_revive_by_a_new_step_hides_again() {
    let mut sequence = hello();
    delete_by(&mut sequence, dot(BEN, 10), ANA, 2, 3);
    revive(&mut sequence, dot(BEN, 10), ANA, 2, 3);
    delete_by(&mut sequence, dot(BEN, 11), ANA, 2, 3);
    assert_eq!(sequence.text(), "hlo");
    assert_ne!(sequence, hello());
}

/// The sequence the spike's first version kept: one entry per character in a plain list, the order of concurrent
/// inserts written out directly. Slow, and plainly right.
#[derive(Default)]
struct Reference {
    items: Vec<(Dot, char, u64, BTreeMap<Dot, bool>)>,
}

impl Reference {
    fn index(&self, dot: Dot) -> Option<usize> {
        self.items.iter().position(|item| item.0 == dot)
    }

    fn insert(&mut self, after: Option<Dot>, first: Dot, lamport: u64, text: &[char]) {
        let taken = |counter| self.index(dot(first.opening, counter)).is_some();
        let counters = first.counter..first.counter + text.len() as u64;
        let mut index = match after {
            None => 0,
            Some(anchor) => match self.index(anchor) {
                Some(index) => index + 1,
                None => return,
            },
        };
        if counters.clone().any(taken) {
            return;
        }
        let key = (lamport, first.opening);
        while index < self.items.len() && (self.items[index].2, self.items[index].0.opening) > key {
            index += 1;
        }
        for (counter, &character) in counters.zip(text) {
            self.items.insert(
                index,
                (dot(first.opening, counter), character, lamport, BTreeMap::new()),
            );
            index += 1;
        }
    }

    /// Takes in the delete of step `by` of `range`, or its revive.
    fn change(&mut self, range: DotRange, by: Dot, revived: bool) {
        for item in &mut self.items {
            if item.0.opening == range.opening && (range.first..=range.last).contains(&item.0.counter) {
                let known = item.3.entry(by).or_insert(revived);
                *known |= revived;
            }
        }
    }

    fn visible(&self) -> Vec<Dot> {
        self.items
            .iter()
            .filter(|item| item.3.values().all(|&revived| revived))
            .map(|item| item.0)
            .collect()
    }
}

/// One random edit; the numbers pick an anchor or a target among the characters there are when it happens.
#[derive(Debug, Clone)]
enum Edit {
    Insert {
        opening: usize,
        anchor: Option<usize>,
        length: usize,
        lamport: u64,
    },
    /// Delete, or revive when `revive`, as step `by` of three.
    Delete {
        target: usize,
        length: u64,
        by: u64,
        revive: bool,
    },
}

fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        3 => (0..3_usize, proptest::option::weighted(0.9, any::<usize>()), 1..5_usize, 0..40_u64)
            .prop_map(|(opening, anchor, length, lamport)| Edit::Insert { opening, anchor, length, lamport }),
        1 => (any::<usize>(), 0..6_u64, 0..3_u64, any::<bool>())
            .prop_map(|(target, length, by, revive)| Edit::Delete { target, length, by, revive }),
    ]
}

/// Makes `edits` to a sequence and to the reference, and checks after each that they agree and the tree keeps its
/// rules. Returns the sequence.
fn check_against_the_reference(edits: &[Edit]) -> Sequence<char> {
    let openings = [ANA, BEN, CEM];
    let mut counters = [0_u64; 3];
    let mut sequence = Sequence::<char>::default();
    let mut reference = Reference::default();
    for (number, edit) in edits.iter().enumerate() {
        let all: Vec<Dot> = reference.items.iter().map(|item| item.0).collect();
        match *edit {
            Edit::Insert {
                opening,
                anchor,
                length,
                lamport,
            } => {
                // An anchor past the characters there are is one that is not here.
                let after = anchor.map(|pick| all.get(pick % (all.len() + 1)).copied().unwrap_or(dot(CEM, 0)));
                let text: Vec<char> = (0..length)
                    .map(|offset| char::from(b'a' + u8::try_from((number + offset) % 26).unwrap()))
                    .collect();
                let first = dot(openings[opening], counters[opening] + 1);
                counters[opening] += length as u64;
                sequence.insert(after, first, lamport, &text);
                reference.insert(after, first, lamport, &text);
            }
            Edit::Delete {
                target,
                length,
                by,
                revive,
            } if !all.is_empty() => {
                let first = all[target % all.len()];
                let range = DotRange {
                    opening: first.opening,
                    first: first.counter,
                    last: first.counter + length,
                };
                let by = dot(CEM, 1_000 + by);
                if revive {
                    sequence.revive(range, by);
                } else {
                    sequence.delete(range, by);
                }
                reference.change(range, by, revive);
            }
            Edit::Delete { .. } => {}
        }
        assert_agrees(&sequence, &reference, number);
    }
    sequence
}

/// The sequence agrees with the reference after edit `number`, and the tree keeps its rules.
fn assert_agrees(sequence: &Sequence<char>, reference: &Reference, number: usize) {
    sequence.tree.check();
    let elements: Vec<(Dot, char, bool)> = sequence
        .elements()
        .map(|element| (element.dot, *element.value, !element.is_visible()))
        .collect();
    let expected: Vec<(Dot, char, bool)> = reference
        .items
        .iter()
        .map(|item| (item.0, item.1, item.3.values().any(|&revived| !revived)))
        .collect();
    assert_eq!(elements, expected, "after edit {number}");
    let visible = reference.visible();
    assert_eq!(sequence.len(), visible.len());
    if let Some(&probe) = visible.get(number % (visible.len() + 1)) {
        let position = number % (visible.len() + 1);
        assert_eq!(sequence.id_at(position), Some(probe), "after edit {number}");
        assert_eq!(sequence.position_of(probe), Some(position), "after edit {number}");
    }
}

proptest! {
    #[test]
    fn the_tree_agrees_with_a_plain_list(edits in proptest::collection::vec(edit(), 1..300)) {
        check_against_the_reference(&edits);
    }
}

fn index(drawn: u64) -> usize {
    usize::try_from(drawn).unwrap()
}

/// The spike's long test: 3,000 random edits of three devices, seeded, against the plain list. By then the tree has
/// several levels, and its depth stays within its logarithmic bound throughout (a guard that counts work, not time).
#[test]
fn three_thousand_random_edits_agree_with_a_plain_list() {
    let mut seed: u64 = 12_345;
    let mut random = move |bound: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % bound
    };
    let edits: Vec<Edit> = (0..3_000)
        .map(|_| match random(4) {
            0 => Edit::Delete {
                target: index(random(1 << 20)),
                length: random(6),
                by: random(3),
                revive: random(3) == 0,
            },
            _ => Edit::Insert {
                opening: index(random(3)),
                anchor: (random(10) != 0).then(|| index(random(1 << 20))),
                length: 1 + index(random(4)),
                lamport: random(3_000),
            },
        })
        .collect();
    let sequence = check_against_the_reference(&edits);
    assert!(sequence.tree.depth() >= 3, "depth {}", sequence.tree.depth());
    assert!(sequence.tree.depth() <= depth_bound(sequence.tree.step_chunk_count()));
}

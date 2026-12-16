//! The sequence on its own: the spike's cases, and the tree against a plain list through random edits.

use proptest::prelude::*;

use super::Sequence;
use super::tree::MAX_RUNS;
use super::tree::check::depth_bound;
use crate::replication::{DeviceId, Dot, DotRange};

const ANA: DeviceId = DeviceId::from_random(0xa11a);
const BEN: DeviceId = DeviceId::from_random(0xbe11);
const CEM: DeviceId = DeviceId::from_random(0xce11);

fn dot(device: DeviceId, counter: u64) -> Dot {
    Dot { device, counter }
}

fn chars(text: &str) -> Vec<char> {
    text.chars().collect()
}

fn insert(sequence: &mut Sequence<char>, after: Option<Dot>, first: Dot, lamport: u64, text: &str) {
    sequence.insert(after, first, lamport, &chars(text));
    sequence.tree.check();
}

fn delete(sequence: &mut Sequence<char>, device: DeviceId, first: u64, last: u64) {
    sequence.delete(DotRange { device, first, last });
    sequence.tree.check();
}

/// "hello" by Ana, one step.
fn hello() -> Sequence<char> {
    let mut sequence = Sequence::<char>::default();
    insert(&mut sequence, None, dot(ANA, 1), 1, "hello");
    sequence
}

#[test]
fn a_leaf_is_split_only_when_more_runs_than_it_holds_come() {
    let mut sequence = Sequence::<char>::default();
    let mut lamport = 0;
    while sequence.tree.run_count() < MAX_RUNS {
        lamport += 1;
        insert(&mut sequence, None, dot(ANA, lamport), lamport, "x");
    }
    assert_eq!(sequence.tree.depth(), 1);
    insert(&mut sequence, None, dot(ANA, lamport + 1), lamport + 1, "x");
    assert_eq!(sequence.tree.depth(), 2);
}

#[test]
fn the_characters_of_one_insert_are_one_run() {
    let sequence = hello();
    assert_eq!(sequence.text(), "hello");
    assert_eq!(sequence.tree.run_count(), 1);
}

#[test]
fn two_inserts_of_one_step_one_after_the_other_join_into_one_run() {
    let mut sequence = Sequence::<char>::default();
    insert(&mut sequence, None, dot(ANA, 1), 1, "he");
    insert(&mut sequence, Some(dot(ANA, 2)), dot(ANA, 3), 1, "llo");
    assert_eq!(sequence.text(), "hello");
    assert_eq!(sequence.tree.run_count(), 1);
}

#[test]
fn keystrokes_of_separate_steps_stay_separate_runs() {
    let mut sequence = Sequence::<char>::default();
    insert(&mut sequence, None, dot(ANA, 1), 1, "h");
    insert(&mut sequence, Some(dot(ANA, 1)), dot(ANA, 2), 2, "i");
    assert_eq!(sequence.text(), "hi");
    assert_eq!(sequence.tree.run_count(), 2);
}

#[test]
fn typing_into_the_middle_of_a_run_splits_it_in_three() {
    let mut sequence = hello();
    insert(&mut sequence, Some(dot(ANA, 2)), dot(BEN, 1), 2, "X");
    assert_eq!(sequence.text(), "heXllo");
    assert_eq!(sequence.tree.run_count(), 3);
}

#[test]
fn deleting_a_word_letter_by_letter_leaves_one_tombstone_run() {
    let mut sequence = hello();
    for counter in [2, 4, 3] {
        delete(&mut sequence, ANA, counter, counter);
    }
    assert_eq!(sequence.text(), "ho");
    assert_eq!(sequence.tree.run_count(), 3);
}

#[test]
fn a_range_deletes_across_runs_and_passes_over_dots_not_here() {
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
fn sequences_cut_into_different_runs_are_equal_when_their_characters_are() {
    let mut joined = Sequence::<char>::default();
    insert(&mut joined, None, dot(ANA, 1), 1, "ab");
    let mut cut = joined.clone();
    cut.tree.split_run((0, 0), 1);
    assert_eq!(cut.tree.run_count(), 2);
    assert_eq!(joined, cut);
    delete(&mut cut, ANA, 1, 1);
    assert_ne!(joined, cut);
}

/// The sequence the spike's first version kept: one entry per character in a plain list, the order of concurrent
/// inserts written out directly. Slow, and plainly right.
#[derive(Default)]
struct Reference {
    items: Vec<(Dot, char, u64, bool)>,
}

impl Reference {
    fn index(&self, dot: Dot) -> Option<usize> {
        self.items.iter().position(|item| item.0 == dot)
    }

    fn insert(&mut self, after: Option<Dot>, first: Dot, lamport: u64, text: &[char]) {
        let taken = |counter| self.index(dot(first.device, counter)).is_some();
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
        let key = (lamport, first.device);
        while index < self.items.len() && (self.items[index].2, self.items[index].0.device) > key {
            index += 1;
        }
        for (counter, &character) in counters.zip(text) {
            self.items
                .insert(index, (dot(first.device, counter), character, lamport, false));
            index += 1;
        }
    }

    fn delete(&mut self, range: DotRange) {
        for item in &mut self.items {
            if item.0.device == range.device && (range.first..=range.last).contains(&item.0.counter) {
                item.3 = true;
            }
        }
    }

    fn visible(&self) -> Vec<Dot> {
        self.items.iter().filter(|item| !item.3).map(|item| item.0).collect()
    }
}

/// One random edit; the numbers pick an anchor or a target among the characters there are when it happens.
#[derive(Debug, Clone)]
enum Edit {
    Insert {
        device: usize,
        anchor: Option<usize>,
        length: usize,
        lamport: u64,
    },
    Delete {
        target: usize,
        length: u64,
    },
}

fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        3 => (0..3_usize, proptest::option::weighted(0.9, any::<usize>()), 1..5_usize, 0..40_u64)
            .prop_map(|(device, anchor, length, lamport)| Edit::Insert { device, anchor, length, lamport }),
        1 => (any::<usize>(), 0..6_u64).prop_map(|(target, length)| Edit::Delete { target, length }),
    ]
}

/// Makes `edits` to a sequence and to the reference, and checks after each that they agree and the tree keeps its
/// rules. Returns the sequence.
fn check_against_the_reference(edits: &[Edit]) -> Sequence<char> {
    let devices = [ANA, BEN, CEM];
    let mut counters = [0_u64; 3];
    let mut sequence = Sequence::<char>::default();
    let mut reference = Reference::default();
    for (number, edit) in edits.iter().enumerate() {
        let all: Vec<Dot> = reference.items.iter().map(|item| item.0).collect();
        match *edit {
            Edit::Insert {
                device,
                anchor,
                length,
                lamport,
            } => {
                // An anchor past the characters there are is one that is not here.
                let after = anchor.map(|pick| all.get(pick % (all.len() + 1)).copied().unwrap_or(dot(CEM, 0)));
                let text: Vec<char> = (0..length)
                    .map(|offset| char::from(b'a' + u8::try_from((number + offset) % 26).unwrap()))
                    .collect();
                let first = dot(devices[device], counters[device] + 1);
                counters[device] += length as u64;
                sequence.insert(after, first, lamport, &text);
                reference.insert(after, first, lamport, &text);
            }
            Edit::Delete { target, length } if !all.is_empty() => {
                let first = all[target % all.len()];
                let range = DotRange {
                    device: first.device,
                    first: first.counter,
                    last: first.counter + length,
                };
                sequence.delete(range);
                reference.delete(range);
            }
            Edit::Delete { .. } => {}
        }
        sequence.tree.check();
        let expected: Vec<(Dot, &char, bool)> = reference.items.iter().map(|item| (item.0, &item.1, item.3)).collect();
        assert_eq!(sequence.elements().collect::<Vec<_>>(), expected, "after edit {number}");
        let visible = reference.visible();
        assert_eq!(sequence.len(), visible.len());
        if let Some(&probe) = visible.get(number % (visible.len() + 1)) {
            let position = number % (visible.len() + 1);
            assert_eq!(sequence.id_at(position), Some(probe), "after edit {number}");
            assert_eq!(sequence.position_of(probe), Some(position), "after edit {number}");
        }
    }
    sequence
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

/// The spike's long run: 3,000 random edits of three devices, seeded, against the plain list. By then the tree has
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
            },
            _ => Edit::Insert {
                device: index(random(3)),
                anchor: (random(10) != 0).then(|| index(random(1 << 20))),
                length: 1 + index(random(4)),
                lamport: random(3_000),
            },
        })
        .collect();
    let sequence = check_against_the_reference(&edits);
    assert!(sequence.tree.depth() >= 3, "depth {}", sequence.tree.depth());
    assert!(sequence.tree.depth() <= depth_bound(sequence.tree.run_count()));
}

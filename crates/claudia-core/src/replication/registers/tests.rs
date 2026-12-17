//! The views of lists and parents, case by case.

use super::Registers;
use crate::replication::{Dot, Key, OpeningId, PositionKey, Primitive, Stamp, Value};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
const PARENT: &str = "parent";
const PLACE: &str = "place";

fn thing(counter: u64) -> Dot {
    Dot { opening: ANA, counter }
}

/// Sets `property` of `of` to `value` in a step of Ben's with Lamport timestamp `lamport`, replacing what stands.
fn set(registers: &mut Registers, of: Dot, property: &str, value: Value, lamport: u64) {
    let key = Key::of(of, property);
    let replaces = registers.get(&key).map_or_default(super::Register::standing);
    let id = Dot {
        opening: BEN,
        counter: lamport,
    };
    let stamp = Stamp { lamport, opening: BEN };
    registers.set(&key, id, stamp, Some(value), &replaces);
}

fn place(registers: &mut Registers, of: Dot, key: &[u8], lamport: u64) {
    set(
        registers,
        of,
        PLACE,
        Value::Position(PositionKey(key.to_vec())),
        lamport,
    );
}

fn parent(registers: &mut Registers, of: Dot, parent: Dot, lamport: u64) {
    set(registers, of, PARENT, Value::Id(parent), lamport);
}

#[test]
fn a_list_is_in_the_order_of_its_keys_and_equal_keys_in_the_order_of_dots() {
    let mut registers = Registers::default();
    place(&mut registers, thing(3), &[5], 1);
    place(&mut registers, thing(2), &[9], 2);
    place(&mut registers, thing(1), &[5], 3);
    assert_eq!(registers.ordered(PLACE), [thing(1), thing(3), thing(2)]);
}

#[test]
fn a_list_holds_only_things_with_a_position_of_its_property() {
    let mut registers = Registers::default();
    place(&mut registers, thing(1), &[5], 1);
    set(&mut registers, thing(2), PLACE, Value::Integer(4), 2);
    set(
        &mut registers,
        thing(3),
        "place2",
        Value::Position(PositionKey(vec![1])),
        3,
    );
    registers.set(
        &Key::of_document(PLACE),
        thing(9),
        Stamp {
            lamport: 4,
            opening: ANA,
        },
        Some(Value::Position(PositionKey(vec![1]))),
        &[],
    );
    assert_eq!(registers.ordered(PLACE), [thing(1)]);
}

#[test]
fn a_moved_thing_stands_at_its_new_key() {
    let mut registers = Registers::default();
    place(&mut registers, thing(1), &[5], 1);
    place(&mut registers, thing(2), &[9], 2);
    place(&mut registers, thing(1), &[200], 3);
    assert_eq!(registers.ordered(PLACE), [thing(2), thing(1)]);
}

#[test]
fn children_are_the_things_of_a_list_with_that_parent() {
    let mut registers = Registers::default();
    for (counter, key) in [(1, 7), (2, 3), (3, 5)] {
        place(&mut registers, thing(counter), &[key], counter);
    }
    parent(&mut registers, thing(1), thing(9), 4);
    parent(&mut registers, thing(2), thing(9), 5);
    parent(&mut registers, thing(3), thing(8), 6);
    assert_eq!(registers.children(thing(9), PARENT, PLACE), [thing(2), thing(1)]);
}

#[test]
fn a_parent_is_read_as_set_and_a_thing_without_one_has_none() {
    let mut registers = Registers::default();
    parent(&mut registers, thing(1), thing(2), 1);
    set(&mut registers, thing(3), PARENT, Value::Integer(2), 2);
    assert_eq!(registers.parent(thing(1), PARENT), Some(thing(2)));
    assert_eq!(registers.parent(thing(2), PARENT), None);
    assert_eq!(registers.parent(thing(3), PARENT), None);
}

#[test]
fn a_thing_that_is_its_own_parent_has_none() {
    let mut registers = Registers::default();
    parent(&mut registers, thing(1), thing(1), 1);
    assert_eq!(registers.parent(thing(1), PARENT), None);
}

#[test]
fn in_a_loop_the_parent_set_last_is_ignored_and_the_others_stand() {
    let mut registers = Registers::default();
    parent(&mut registers, thing(1), thing(2), 1);
    parent(&mut registers, thing(2), thing(3), 3);
    parent(&mut registers, thing(3), thing(1), 2);
    assert_eq!(registers.parent(thing(1), PARENT), Some(thing(2)));
    assert_eq!(registers.parent(thing(2), PARENT), None);
    assert_eq!(registers.parent(thing(3), PARENT), Some(thing(1)));
}

#[test]
fn a_thing_that_leads_into_a_loop_keeps_its_parent() {
    let mut registers = Registers::default();
    parent(&mut registers, thing(1), thing(2), 9);
    parent(&mut registers, thing(2), thing(3), 1);
    parent(&mut registers, thing(3), thing(2), 2);
    assert_eq!(registers.parent(thing(1), PARENT), Some(thing(2)));
    assert_eq!(registers.parent(thing(2), PARENT), Some(thing(3)));
    assert_eq!(registers.parent(thing(3), PARENT), None);
}

#[test]
fn a_loop_closed_by_one_step_is_broken_at_the_greater_dot() {
    let mut registers = Registers::default();
    let stamp = Stamp {
        lamport: 1,
        opening: BEN,
    };
    for (of, to) in [(thing(1), thing(2)), (thing(2), thing(1))] {
        registers.set(&Key::of(of, PARENT), thing(7), stamp, Some(Value::Id(to)), &[]);
    }
    assert_eq!(registers.parent(thing(1), PARENT), Some(thing(2)));
    assert_eq!(registers.parent(thing(2), PARENT), None);
}

#[test]
fn setting_replaces_what_stands() {
    let mut registers = Registers::default();
    let key = Key::of(thing(1), PLACE);
    assert_eq!(
        registers.setting(key.clone(), None),
        Primitive::Set {
            register: key.clone(),
            value: None,
            replaces: Vec::new()
        }
    );
    place(&mut registers, thing(1), &[5], 1);
    let Primitive::Set { replaces, .. } = registers.setting(key.clone(), None) else {
        panic!("a set");
    };
    assert_eq!(
        replaces,
        [Dot {
            opening: BEN,
            counter: 1
        }]
    );
    assert_eq!(registers.value(&key), Some(&Value::Position(PositionKey(vec![5]))));
}

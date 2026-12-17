//! The footprint index against a walk through every footprint, over random steps.

use std::collections::BTreeSet;

use proptest::prelude::*;

use super::FootprintIndex;
use crate::replication::{
    AllowAll, AuthorId, DeviceId, Dot, DotRange, Footprint, History, Key, Primitive, Primitives, Value,
};

const ANA: DeviceId = DeviceId::from_random(0xa11a);
const BEN: DeviceId = DeviceId::from_random(0xbe11);
const CEM: DeviceId = DeviceId::from_random(0xce11);

fn device() -> impl Strategy<Value = DeviceId> {
    prop_oneof![Just(ANA), Just(BEN)]
}

/// A thing of a few, on two devices, so that steps meet often.
fn thing() -> impl Strategy<Value = Dot> {
    (device(), 1..6_u64).prop_map(|(device, counter)| Dot { device, counter })
}

/// A range of things, sometimes empty (first after last).
fn range() -> impl Strategy<Value = DotRange> {
    (device(), 0..7_u64, 0..7_u64).prop_map(|(device, first, last)| DotRange { device, first, last })
}

fn primitive() -> impl Strategy<Value = Primitive> {
    prop_oneof![
        thing().prop_map(|thing| Primitive::Insert {
            sequence: Key::of(thing, "text"),
            after: None,
            text: "a".to_owned(),
        }),
        (thing(), prop::collection::vec(range(), 1..3)).prop_map(|(thing, ranges)| Primitive::DeleteIds {
            sequence: Key::of(thing, "rows"),
            ranges,
        }),
        (
            thing(),
            prop_oneof![Just("colour"), Just("parent")],
            prop::option::of(thing())
        )
            .prop_map(|(thing, property, named)| Primitive::Set {
                register: Key::of(thing, property),
                value: Some(named.map_or(Value::Integer(1), Value::Id)),
                replaces: Vec::new(),
            }),
    ]
}

fn primitives() -> impl Strategy<Value = Primitives> {
    prop::collection::vec(primitive(), 1..4).prop_map(Primitives)
}

/// The index of a history of `steps`, all made on one device, with the footprint of each.
fn indexed(steps: Vec<Primitives>) -> (FootprintIndex, Vec<Footprint>) {
    let mut history = History::new(CEM);
    for payload in steps {
        history.make(AuthorId(1), 0, payload, &AllowAll);
    }
    let mut index = FootprintIndex::default();
    index.take_in(&history, 0);
    let footprints = history
        .steps()
        .iter()
        .map(|step| Footprint::of(&step.payload))
        .collect();
    (index, footprints)
}

fn numbers(footprints: &[Footprint], test: impl Fn(&Footprint) -> bool) -> BTreeSet<usize> {
    (0..footprints.len())
        .filter(|&number| test(&footprints[number]))
        .collect()
}

proptest! {
    #[test]
    fn it_finds_the_steps_that_use_what_a_footprint_removes(
        steps in prop::collection::vec(primitives(), 1..12),
        query in primitives(),
    ) {
        let (index, footprints) = indexed(steps);
        let query = Footprint::of(&query);
        let found: BTreeSet<usize> = index.using_removed(&query).collect();
        let used = |footprint: &Footprint| footprint.uses().any(|thing| query.removes_thing(thing));
        prop_assert_eq!(found, numbers(&footprints, used));
    }

    /// Removers are found by the first id of each range they remove: every one is among them, with others whose range
    /// starts before the thing on its device.
    #[test]
    fn it_finds_every_step_that_removes_what_a_footprint_uses(
        steps in prop::collection::vec(primitives(), 1..12),
        query in primitives(),
    ) {
        let (index, footprints) = indexed(steps);
        let query = Footprint::of(&query);
        let found: BTreeSet<usize> = index.removing_used(&query).collect();
        let removing = |footprint: &Footprint| query.uses().any(|thing| footprint.removes_thing(thing));
        prop_assert!(found.is_superset(&numbers(&footprints, removing)));
        let starts_before = |footprint: &Footprint| {
            footprint.removes.iter().any(|range| {
                query.uses().any(|thing| range.device == thing.device && range.first <= thing.counter)
            })
        };
        prop_assert!(found.is_subset(&numbers(&footprints, starts_before)));
    }

    #[test]
    fn it_finds_the_steps_that_set_a_footprints_registers(
        steps in prop::collection::vec(primitives(), 1..12),
        query in primitives(),
    ) {
        let (index, footprints) = indexed(steps);
        let query = Footprint::of(&query);
        let found: BTreeSet<usize> = index.setting(&query).collect();
        prop_assert_eq!(found, numbers(&footprints, |footprint| !footprint.sets.is_disjoint(&query.sets)));
    }

    /// Steps made on one device bring nothing in, so a step touches what its own footprint meets.
    #[test]
    fn it_keeps_each_steps_footprint_and_what_it_touches(
        steps in prop::collection::vec(primitives(), 1..12),
        held in prop::collection::vec(range(), 0..3),
    ) {
        let (index, footprints) = indexed(steps);
        for (number, footprint) in footprints.iter().enumerate() {
            prop_assert_eq!(index.footprint(number), footprint);
            prop_assert_eq!(index.touches(number, &held), footprint.meets(&held));
        }
    }
}

fn insert_into(thing: Dot) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of(thing, "text"),
        after: None,
        text: "a".to_owned(),
    }])
}

/// Taking steps in from a later number indexes them as taking them all in at once does.
#[test]
fn taking_steps_in_twice_indexes_them_as_once() {
    let removal = Primitives(vec![Primitive::DeleteIds {
        sequence: Key::of_document("rows"),
        ranges: vec![DotRange {
            device: ANA,
            first: 1,
            last: 2,
        }],
    }]);
    let mut history = History::new(CEM);
    history.make(
        AuthorId(1),
        0,
        insert_into(Dot {
            device: ANA,
            counter: 1,
        }),
        &AllowAll,
    );
    let mut twice = FootprintIndex::default();
    twice.take_in(&history, 0);
    history.make(
        AuthorId(1),
        0,
        insert_into(Dot {
            device: ANA,
            counter: 2,
        }),
        &AllowAll,
    );
    history.make(AuthorId(1), 0, removal.clone(), &AllowAll);
    twice.take_in(&history, 1);
    let mut once = FootprintIndex::default();
    once.take_in(&history, 0);
    let removal = Footprint::of(&removal);
    let using = |index: &FootprintIndex| index.using_removed(&removal).collect::<Vec<_>>();
    assert_eq!(using(&twice), [0, 1]);
    assert_eq!(using(&twice), using(&once));
    let used = Footprint::of(&insert_into(Dot {
        device: ANA,
        counter: 2,
    }));
    let removing = |index: &FootprintIndex| index.removing_used(&used).collect::<Vec<_>>();
    assert_eq!(removing(&twice), [2]);
    assert_eq!(removing(&twice), removing(&once));
}

/// A merge touches what it brings in (P2P design, decision 21): the steps of the merged branch, not those of its own.
#[test]
fn a_merge_touches_what_it_brings_in() {
    let (on_main, on_branch) = (
        Dot {
            device: ANA,
            counter: 1,
        },
        Dot {
            device: BEN,
            counter: 1,
        },
    );
    let mut history = History::new(CEM);
    let creating = history.make(AuthorId(1), 0, insert_into(on_main), &AllowAll).id;
    let first = creating;
    let started = history.next_step(AuthorId(1), 0, insert_into(on_branch), vec![first], None, |id| id);
    let branch_head = started.last();
    history.deliver_checked(started, &AllowAll);
    let merge = history.next_step(
        AuthorId(1),
        0,
        Primitives(Vec::new()),
        vec![first, branch_head],
        None,
        |_| creating,
    );
    history.deliver_checked(merge, &AllowAll);
    let mut index = FootprintIndex::default();
    index.take_in(&history, 0);
    assert!(index.touches(2, &[DotRange::of(on_branch)]));
    assert!(!index.touches(2, &[DotRange::of(on_main)]));
    assert!(!index.touches(0, &[DotRange::of(on_branch)]));
}

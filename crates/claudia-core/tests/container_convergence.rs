//! Property tests of the containers besides texts: replicas that set registers, move things in a list, change
//! parents and insert and delete rows at once, and meet at random, end with the same content in every order of
//! delivery; parents read never loop, and a list is in one total order everywhere.

use claudia_core::replication::{
    AllowAll, AuthorId, DeviceId, Dot, DotRange, Key, PositionKey, Primitive, Primitives, Registers, Replica, Sequence,
    Step, Value,
};
use proptest::prelude::*;

const DEVICES: [DeviceId; 3] = [
    DeviceId::from_random(0xa11a),
    DeviceId::from_random(0xbe11),
    DeviceId::from_random(0xce11),
];
const AUTHOR: AuthorId = AuthorId(7);
const THINGS: u64 = 5;
const PLACE: &str = "place";
const PARENT: &str = "parent";

/// The things of the tests: five dots no step uses, so that their registers are all that names them.
fn thing(number: u64) -> Dot {
    Dot {
        device: DeviceId::from_random(0xf0),
        counter: number % THINGS + 1,
    }
}

fn rows_key() -> Key {
    Key::of_document("rows")
}

/// One thing that happens while three devices work on one document. Positions are picked among what the device's
/// replica shows when it happens.
#[derive(Debug, Clone)]
enum Event {
    /// Set a property of a thing to a number.
    Set {
        device: usize,
        thing: u64,
        property: u8,
        value: i64,
    },
    /// Move `count` things, from `thing` on, to a place in the list, in one step.
    Move {
        device: usize,
        thing: u64,
        count: u64,
        place: usize,
    },
    /// Give a thing another thing as its parent.
    Reparent { device: usize, thing: u64, parent: u64 },
    /// Insert `count` rows at a position.
    InsertRows { device: usize, position: usize, count: u32 },
    /// Delete the row at a position.
    DeleteRow { device: usize, position: usize },
    /// The device `to` receives what `from` has, in an order drawn from `order`.
    Meet { from: usize, to: usize, order: Vec<usize> },
}

fn event() -> impl Strategy<Value = Event> {
    let device = 0..3_usize;
    prop_oneof![
        2 => (device.clone(), any::<u64>(), 0..2_u8, -3..3_i64)
            .prop_map(|(device, thing, property, value)| Event::Set { device, thing, property, value }),
        3 => (device.clone(), any::<u64>(), 1..3_u64, any::<usize>())
            .prop_map(|(device, thing, count, place)| Event::Move { device, thing, count, place }),
        3 => (device.clone(), any::<u64>(), any::<u64>())
            .prop_map(|(device, thing, parent)| Event::Reparent { device, thing, parent }),
        1 => (device.clone(), any::<usize>(), 1..3_u32)
            .prop_map(|(device, position, count)| Event::InsertRows { device, position, count }),
        1 => (device, any::<usize>()).prop_map(|(device, position)| Event::DeleteRow { device, position }),
        2 => (0..3_usize, 0..3_usize, proptest::collection::vec(any::<usize>(), 64))
            .prop_map(|(from, to, order)| Event::Meet { from, to, order }),
    ]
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

/// The place key of `thing` on `registers`.
fn key_of(registers: &Registers, thing: Dot) -> Option<PositionKey> {
    match registers.value(&Key::of(thing, PLACE)) {
        Some(Value::Position(key)) => Some(key.clone()),
        _ => None,
    }
}

/// What moving `count` things from `first` on to `place` in the list lowers into, on `replica`.
fn lower_move(replica: &Replica, device: DeviceId, first: u64, count: u64, place: usize) -> Vec<Primitive> {
    let registers = replica.content().registers();
    let first = first % THINGS;
    let moved: Vec<Dot> = (first..first + count).map(thing).collect();
    let others: Vec<Dot> = registers
        .ordered(PLACE)
        .into_iter()
        .filter(|other| !moved.contains(other))
        .collect();
    let place = place % (others.len() + 1);
    let before = place.checked_sub(1).and_then(|at| key_of(registers, others[at]));
    let after = others.get(place).and_then(|&next| key_of(registers, next));
    let keys = PositionKey::between(
        before.as_ref(),
        after.as_ref(),
        device,
        u32::try_from(count).unwrap_or(1),
    );
    moved
        .into_iter()
        .zip(keys)
        .map(|(moved, key)| registers.setting(Key::of(moved, PLACE), Some(Value::Position(key))))
        .collect()
}

/// What `event` on `device` lowers into, on `replica`; `None` for a meeting.
fn lower(replica: &Replica, device: DeviceId, event: &Event) -> Option<Vec<Primitive>> {
    let registers = replica.content().registers();
    let rows = replica.content().id_list(&rows_key());
    let row_count = rows.map_or(0, Sequence::len);
    Some(match *event {
        Event::Set {
            thing: of,
            property,
            value,
            ..
        } => vec![registers.setting(Key::of(thing(of), &format!("p{property}")), Some(Value::Integer(value)))],
        Event::Move {
            thing, count, place, ..
        } => lower_move(replica, device, thing, count, place),
        Event::Reparent { thing: of, parent, .. } => {
            vec![registers.setting(Key::of(thing(of), PARENT), Some(Value::Id(thing(parent))))]
        }
        Event::InsertRows { position, count, .. } => vec![Primitive::InsertIds {
            sequence: rows_key(),
            after: (position % (row_count + 1))
                .checked_sub(1)
                .and_then(|before| rows.and_then(|rows| rows.id_at(before))),
            count,
        }],
        Event::DeleteRow { position, .. } => {
            let Some(row) = rows.and_then(|rows| rows.id_at(position % row_count.max(1))) else {
                return Some(Vec::new());
            };
            vec![Primitive::Delete {
                sequence: rows_key(),
                ranges: vec![DotRange {
                    device: row.device,
                    first: row.counter,
                    last: row.counter,
                }],
            }]
        }
        Event::Meet { .. } => return None,
    })
}

/// The working replicas and two newcomers, each given every step made in an order of its own.
fn everyone_after_delivery(events: &[Event], order: &[usize]) -> Vec<Replica> {
    let mut replicas: Vec<Replica> = DEVICES.iter().map(|&device| Replica::new(device)).collect();
    for event in events {
        if let Event::Meet { from, to, order } = event {
            for step in deal(replicas[*from].history().steps(), order) {
                replicas[*to].receive(step, &AllowAll);
            }
            continue;
        }
        let device = match *event {
            Event::Set { device, .. }
            | Event::Move { device, .. }
            | Event::Reparent { device, .. }
            | Event::InsertRows { device, .. }
            | Event::DeleteRow { device, .. } => device,
            Event::Meet { .. } => unreachable!("handled above"),
        };
        if let Some(primitives) = lower(&replicas[device], DEVICES[device], event) {
            replicas[device].make(AUTHOR, 0, Primitives(primitives), &AllowAll);
        }
    }
    let made: Vec<Step<Primitives>> = replicas
        .iter()
        .zip(DEVICES)
        .flat_map(|(replica, device)| {
            replica
                .history()
                .steps()
                .iter()
                .filter(move |step| step.id.device == device)
        })
        .cloned()
        .collect();
    replicas.push(Replica::new(DeviceId::from_random(0xd0)));
    replicas.push(Replica::new(DeviceId::from_random(0xe0)));
    for (number, replica) in replicas.iter_mut().enumerate() {
        let shifted: Vec<usize> = order.iter().map(|drawn| drawn.wrapping_add(number)).collect();
        for step in deal(&made, &shifted) {
            replica.receive(step, &AllowAll);
        }
    }
    replicas
}

proptest! {
    /// The content includes every register's losers (D3037): they are the same everywhere too.
    #[test]
    fn replicas_that_set_move_reparent_and_edit_rows_at_once_end_with_the_same_content(
        events in proptest::collection::vec(event(), 0..40),
        order in proptest::collection::vec(any::<usize>(), 64),
    ) {
        let replicas = everyone_after_delivery(&events, &order);
        for replica in &replicas {
            prop_assert_eq!(replica.content(), replicas[0].content());
        }
    }

    #[test]
    fn following_parents_always_ends(
        events in proptest::collection::vec(event(), 0..40),
        order in proptest::collection::vec(any::<usize>(), 64),
    ) {
        for replica in &everyone_after_delivery(&events, &order) {
            let registers = replica.content().registers();
            for counter in 0..THINGS {
                let mut at = thing(counter);
                let mut steps = 0;
                while let Some(parent) = registers.parent(at, PARENT) {
                    at = parent;
                    steps += 1;
                    prop_assert!(steps <= THINGS, "the parents of {:?} loop", thing(counter));
                }
            }
        }
    }

    #[test]
    fn a_list_is_in_one_total_order_the_same_everywhere(
        events in proptest::collection::vec(event(), 0..40),
        order in proptest::collection::vec(any::<usize>(), 64),
    ) {
        let replicas = everyone_after_delivery(&events, &order);
        for replica in &replicas {
            let registers = replica.content().registers();
            let list = registers.ordered(PLACE);
            prop_assert_eq!(&list, &replicas[0].content().registers().ordered(PLACE));
            let places: Vec<(Option<PositionKey>, Dot)> =
                list.iter().map(|&thing| (key_of(registers, thing), thing)).collect();
            prop_assert!(places.windows(2).all(|pair| pair[0] < pair[1]));
        }
    }
}

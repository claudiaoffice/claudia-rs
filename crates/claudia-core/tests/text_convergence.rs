//! Property tests of the text: replicas that type, delete and split paragraphs at once and meet at random end with
//! the same text in every order of delivery, and words typed at one place at once never interleave (D3033).

use claudia_core::replication::{
    AllowAll, AuthorId, DeviceId, Dot, DotRange, Key, PARAGRAPH_MARKER, Primitive, Primitives, Replica, Rights,
    Sequence, Step,
};
use proptest::prelude::*;

const DEVICES: [DeviceId; 3] = [
    DeviceId::from_random(0xa11a),
    DeviceId::from_random(0xbe11),
    DeviceId::from_random(0xce11),
];
const AUTHOR: AuthorId = AuthorId(7);

/// The key of the text the tests type in.
fn key() -> Key {
    Key::of_document("body")
}

/// The text of `replica`, empty if nothing was ever typed.
fn body(replica: &Replica) -> Sequence<char> {
    replica.content().text(&key()).cloned().unwrap_or_default()
}

/// One thing that happens while three devices work on one text. Positions are picked among the visible characters
/// of the device's replica when it happens.
#[derive(Debug, Clone)]
enum Event {
    /// Type `text` at a position, as one step.
    Type {
        device: usize,
        position: usize,
        text: String,
    },
    /// Delete up to `length` visible characters from a position, and type `text` there in the same step.
    Replace {
        device: usize,
        position: usize,
        length: usize,
        text: String,
    },
    /// The device `to` receives what `from` has, in an order drawn from `order`.
    Meet { from: usize, to: usize, order: Vec<usize> },
}

fn typed_text() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        prop_oneof![4 => proptest::char::range('a', 'z'), 1 => Just(PARAGRAPH_MARKER)],
        0..4,
    )
    .prop_map(|characters| characters.into_iter().collect())
}

fn event() -> impl Strategy<Value = Event> {
    prop_oneof![
        3 => (0..3_usize, any::<usize>(), typed_text())
            .prop_map(|(device, position, text)| Event::Type { device, position, text }),
        2 => (0..3_usize, any::<usize>(), 1..5_usize, typed_text())
            .prop_map(|(device, position, length, text)| Event::Replace { device, position, length, text }),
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

/// The dots in `dots` as ranges of consecutive dots of one device.
fn ranges(mut dots: Vec<Dot>) -> Vec<DotRange> {
    dots.sort();
    let mut ranges: Vec<DotRange> = Vec::new();
    for dot in dots {
        match ranges.last_mut() {
            Some(range) if range.device == dot.device && range.last + 1 == dot.counter => range.last = dot.counter,
            _ => ranges.push(DotRange {
                device: dot.device,
                first: dot.counter,
                last: dot.counter,
            }),
        }
    }
    ranges
}

/// What typing `text` at `position` and deleting `length` characters from there lowers into, on `replica`.
fn lower(replica: &Replica, position: usize, length: usize, text: String) -> Primitives {
    let sequence = body(replica);
    let position = position % (sequence.len() + 1);
    let deleted: Vec<Dot> = (position..position + length)
        .filter_map(|at| sequence.id_at(at))
        .collect();
    let after = position.checked_sub(1).and_then(|before| sequence.id_at(before));
    let mut primitives = Vec::new();
    if !deleted.is_empty() {
        primitives.push(Primitive::Delete {
            sequence: key(),
            ranges: ranges(deleted),
        });
    }
    primitives.push(Primitive::Insert {
        sequence: key(),
        after,
        text,
    });
    Primitives(primitives)
}

/// Refuses every step whose Lamport timestamp is a multiple of 4: a check that depends only on the step.
struct RefuseEveryFourth;

impl Rights<Primitives> for RefuseEveryFourth {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        !step.lamport.is_multiple_of(4)
    }
}

/// The three working replicas after `events`.
fn work(events: Vec<Event>, rights: &impl Rights<Primitives>) -> Vec<Replica> {
    let mut replicas: Vec<Replica> = DEVICES.iter().map(|&device| Replica::new(device)).collect();
    for event in events {
        let (device, primitives) = match event {
            Event::Type { device, position, text } => (device, lower(&replicas[device], position, 0, text)),
            Event::Replace {
                device,
                position,
                length,
                text,
            } => (device, lower(&replicas[device], position, length, text)),
            Event::Meet { from, to, order } => {
                for step in deal(replicas[from].history().steps(), &order) {
                    replicas[to].receive(step, rights);
                }
                continue;
            }
        };
        replicas[device].make(AUTHOR, 0, primitives, rights);
    }
    replicas
}

/// The working replicas and two newcomers, each given every step made in an order of its own.
fn everyone_after_delivery(events: Vec<Event>, order: &[usize], rights: &impl Rights<Primitives>) -> Vec<Replica> {
    let mut replicas = work(events, rights);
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
            replica.receive(step, rights);
        }
    }
    replicas
}

proptest! {
    #[test]
    fn replicas_that_edit_at_once_end_with_the_same_text(
        events in proptest::collection::vec(event(), 0..40),
        order in proptest::collection::vec(any::<usize>(), 64),
    ) {
        let replicas = everyone_after_delivery(events, &order, &AllowAll);
        for replica in &replicas {
            prop_assert_eq!(body(replica), body(&replicas[0]));
        }
    }

    #[test]
    fn refused_steps_leave_the_same_text_everywhere(
        events in proptest::collection::vec(event(), 0..40),
        order in proptest::collection::vec(any::<usize>(), 64),
    ) {
        let replicas = everyone_after_delivery(events, &order, &RefuseEveryFourth);
        for replica in &replicas {
            prop_assert_eq!(body(replica), body(&replicas[0]));
        }
    }

    /// D3033: two devices type a word each, a keystroke per step, at one place without seeing each other; after any
    /// order of delivery each word stands whole. Ben may have made other steps before, so either may win the place.
    #[test]
    fn words_typed_at_one_place_at_once_never_interleave(
        ana_keys in 1..6_usize,
        ben_keys in 1..6_usize,
        ben_before in 0..3_usize,
        order in proptest::collection::vec(any::<usize>(), 64),
    ) {
        let [mut ana, mut ben, _] = DEVICES.map(Replica::new);
        ana.make(AUTHOR, 0, Primitives(vec![Primitive::Insert {
        sequence: key(), after: None, text: "xy".to_owned() }]), &AllowAll);
        ben.receive(ana.history().steps()[0].clone(), &AllowAll);
        for _ in 0..ben_before {
            let end = body(&ben).id_at(body(&ben).len() - 1);
            ben.make(AUTHOR, 0, Primitives(vec![Primitive::Insert {
        sequence: key(), after: end, text: "z".to_owned() }]), &AllowAll);
        }
        let ana_word = type_word(&mut ana, ana_keys);
        let ben_word = type_word(&mut ben, ben_keys);
        for step in deal(ben.history().steps(), &order) {
            ana.receive(step, &AllowAll);
        }
        for step in deal(ana.history().steps(), &order) {
            ben.receive(step, &AllowAll);
        }
        prop_assert_eq!(body(&ana), body(&ben));
        for word in [ana_word, ben_word] {
            let positions: Vec<usize> = word.iter().filter_map(|&dot| body(&ana).position_of(dot)).collect();
            let whole: Vec<usize> = (positions[0]..positions[0] + word.len()).collect();
            prop_assert_eq!(positions, whole);
        }
    }
}

/// Types `keys` characters after the first character of `replica`'s text, each a step after the one before.
/// Returns their dots.
fn type_word(replica: &mut Replica, keys: usize) -> Vec<Dot> {
    let mut after = body(replica).id_at(0);
    let mut word = Vec::new();
    for _ in 0..keys {
        let insert = Primitive::Insert {
            sequence: key(),
            after,
            text: "k".to_owned(),
        };
        let Ok(step) = replica.make(AUTHOR, 0, Primitives(vec![insert]), &AllowAll);
        let id = step.id;
        word.push(id);
        after = Some(id);
    }
    word
}

//! How long a replica takes for 10,000 steps of two devices: to take them in one by one, and to open its store again.
#![expect(clippy::print_stdout, reason = "a program that says what it measured")]

use std::time::Instant;

use claudia_core::replication::{AllowAll, AuthorId, Key, OpeningId, Primitive, Primitives, Replica};

const STEPS: u64 = 10_000;

fn main() {
    let typing = |text: &str| {
        Primitives(vec![Primitive::Insert {
            sequence: Key::of_document("body"),
            after: None,
            text: text.to_owned(),
        }])
    };
    let mut ana = Replica::new(OpeningId::from_random(1));
    let Ok(creating) = ana.create(AuthorId(1), 0, typing("\n"), &AllowAll).cloned() else {
        return;
    };
    let mut ben = Replica::new(OpeningId::from_random(2));
    let Ok(_) = ben.receive(creating, &AllowAll);
    for number in 0..STEPS / 2 {
        let _ = ana.make(AuthorId(1), number, typing("hello "), &AllowAll);
        let _ = ben.make(AuthorId(2), number, typing("world "), &AllowAll);
    }
    let steps: Vec<_> = ana
        .history()
        .steps()
        .iter()
        .chain(&ben.history().steps()[1..])
        .cloned()
        .collect();
    let mut reader = Replica::new(OpeningId::from_random(3));
    let begun = Instant::now();
    for step in steps {
        let Ok(_) = reader.receive(step, &AllowAll);
    }
    println!("taken in: {:?}", begun.elapsed());
    let store = reader.store().clone();
    let begun = Instant::now();
    let opened = Replica::open(OpeningId::from_random(4), store, &AllowAll);
    println!("opened: {:?}", begun.elapsed());
    assert!(opened.is_ok_and(|opened| opened.content() == reader.content()));
}

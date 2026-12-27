//! How long judging a long history again takes (Taiga #1214, D3197), as when Ana's device confirms Ben:
//! `cargo run --release -p claudia-core --example judge_again`. Three authors type a document of `steps` steps of `letters`
//! letters each; then one of them counts no more, and again.

#![expect(clippy::print_stdout, reason = "its output is what it is for")]

use std::time::Instant;

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Key, LockEntry, OpeningId, Primitive, Primitives, Replica, Rights, Step,
};

/// Lets everybody write but one.
struct Without(AuthorId);

impl Rights<Primitives> for Without {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        step.author != self.0
    }

    fn allows_lock(&self, entry: &LockEntry) -> bool {
        entry.author != self.0
    }
}

fn main() {
    println!(
        "{:>7} steps {:>9} characters {:>10} {:>10} {:>10}",
        "", "", "opening", "out", "in again"
    );
    for (steps, letters) in [(1_000, 20), (10_000, 20), (50_000, 20)] {
        let mut replica = Replica::new(OpeningId::from_random(1));
        let body = Key::of_document("body");
        let _created = replica.create(AuthorId(0), 0, Primitives::default(), &AllowAll);
        let mut last = None;
        for number in 0..steps {
            let author = AuthorId(number % 3);
            let typed = Primitives(vec![Primitive::Insert {
                sequence: body.clone(),
                after: last,
                text: "x".repeat(letters),
            }]);
            let Ok(step) = replica.make(author, number, typed, &AllowAll) else {
                return;
            };
            last = Some(step.id);
        }
        replica.branch(&Branch::Main);
        let all: Vec<_> = replica.history().steps().to_vec();
        let started = Instant::now();
        let mut fresh = Replica::new(OpeningId::from_random(2));
        for step in all {
            let _taken = fresh.receive(step, &AllowAll);
        }
        let opening = started.elapsed();
        let mut judged = |without| {
            let started = Instant::now();
            assert!(fresh.judge_again(&Without(AuthorId(without))), "something changed");
            started.elapsed()
        };
        let (out, back) = (judged(1), judged(99));
        let characters = steps * letters as u64;
        println!("{steps:>7} steps {characters:>9} characters {opening:>10.1?} {out:>10.1?} {back:>10.1?}");
    }
}

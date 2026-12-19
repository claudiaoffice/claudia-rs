//! Limits on what other devices send (D3163): waiting steps and lock entries dropped by id, so that the document host
//! can drop one connection's share of the causal buffer (`waiting.rs`); the parents of a step or lock entry refused on
//! unsealing (`unsealing.rs`); and a step or lock entry over a limit never made (`making.rs`).

#[path = "../document/mod.rs"]
mod document;

mod every_maker;
mod making;
mod waiting;

use claudia_core::replication::{
    AllowAll, AuthorId, Dot, Key, OpeningId, Primitive, Primitives, Replica, Sequence, Step,
};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
const AUTHOR: AuthorId = AuthorId(7);

/// Three steps Ana made, typing "abc" a letter at a time, after the creating step.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn abc() -> Vec<Step<Primitives>> {
    let mut ana = document::replica(ANA);
    let mut after = None;
    for letter in ["a", "b", "c"] {
        let step = ana
            .make(AUTHOR, 0, typing(after, letter), &AllowAll)
            .expect("nothing holds what it touches");
        after = Some(step.id);
    }
    ana.history().steps()[1..].to_vec()
}

fn text() -> Key {
    Key::of_document("text")
}

/// Typing `typed` into the text, after the character `after` or at its head.
fn typing(after: Option<Dot>, typed: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: text(),
        after,
        text: typed.to_owned(),
    }])
}

fn words(replica: &Replica) -> String {
    replica.content().text(&text()).map_or_else(String::new, Sequence::text)
}

fn dot(opening: OpeningId, counter: u64) -> Dot {
    Dot { opening, counter }
}

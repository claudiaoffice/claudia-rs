//! Content the kernel makes, for the text model's tests: a compose Ana creates, with its first paragraph break, and
//! Ben's replica of it; steps made on either and exchanged between them.
#![expect(
    clippy::expect_used,
    reason = "the tests, where a step not made or not kept is the failure wanted"
)]

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, DotRange, Key, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica,
    Sequence,
};
use proptest::prelude::*;

pub(crate) const ANA: OpeningId = OpeningId::from_random(0xa11a);
pub(crate) const BEN: OpeningId = OpeningId::from_random(0xbe11);
pub(crate) const HER: AuthorId = AuthorId(1);
pub(crate) const HIM: AuthorId = AuthorId(2);

/// The first paragraph break of the compose Ana creates: the first dot of her creating step.
pub(crate) const FIRST: Dot = Dot {
    opening: ANA,
    counter: 1,
};

pub(crate) fn dot(opening: OpeningId, counter: u64) -> Dot {
    Dot { opening, counter }
}

pub(crate) fn key() -> Key {
    Key::of_document("body")
}

/// `text` with `¶` written for a paragraph break.
pub(crate) fn with_breaks(text: &str) -> String {
    text.replace('¶', &PARAGRAPH_BREAK.to_string())
}

pub(crate) fn insert(after: Option<Dot>, text: &str) -> Primitive {
    Primitive::Insert {
        sequence: key(),
        after,
        text: with_breaks(text),
    }
}

pub(crate) fn delete(opening: OpeningId, first: u64, last: u64) -> Primitive {
    Primitive::Delete {
        sequence: key(),
        ranges: vec![DotRange { opening, first, last }],
    }
}

/// Makes a step of `primitives` on `replica`'s main branch and returns its id, the dot of its first character.
pub(crate) fn make(replica: &mut Replica, author: AuthorId, primitives: Vec<Primitive>) -> Dot {
    replica
        .make(author, 0, Primitives(primitives), &AllowAll)
        .expect("nothing holds what it touches")
        .id
}

/// A compose Ana created, holding its first paragraph break `FIRST`, and Ben's replica of it.
pub(crate) fn compose() -> (Replica, Replica) {
    let mut ana = Replica::new(ANA);
    let created = ana
        .create(HER, 0, Primitives(vec![insert(None, "¶")]), &AllowAll)
        .expect("an empty replica creates a document")
        .clone();
    let mut ben = Replica::new(BEN);
    ben.receive(created, &AllowAll).expect("the store keeps the step");
    (ana, ben)
}

/// Each replica receives every step of the other.
pub(crate) fn exchange(ana: &mut Replica, ben: &mut Replica) {
    for step in ben.history().steps().to_vec() {
        ana.receive(step, &AllowAll).expect("the store keeps the step");
    }
    for step in ana.history().steps().to_vec() {
        ben.receive(step, &AllowAll).expect("the store keeps the step");
    }
}

/// The compose's body as `replica` holds it.
pub(crate) fn body(replica: &Replica) -> Sequence<char> {
    replica.content().text(&key()).cloned().unwrap_or_default()
}

/// One event of a property: a device edits what it shows, undoes its last step, or the two replicas exchange their
/// steps.
#[derive(Debug, Clone)]
pub(crate) enum Event {
    /// Ana (`by_ana`) or Ben deletes up to `length` visible characters from `position` and types `typed` there, at
    /// the start of the text when there is nothing before.
    Edit {
        by_ana: bool,
        position: usize,
        length: usize,
        typed: String,
    },
    /// Ana or Ben undoes the last step of theirs that may be undone, the creating step included.
    Undo {
        by_ana: bool,
    },
    Exchange,
}

pub(crate) fn event() -> impl Strategy<Value = Event> {
    prop_oneof![
        6 => (any::<bool>(), any::<usize>(), 0..3_usize, "[ab¶]{0,3}")
            .prop_map(|(by_ana, position, length, typed)| Event::Edit { by_ana, position, length, typed }),
        1 => any::<bool>().prop_map(|by_ana| Event::Undo { by_ana }),
        2 => Just(Event::Exchange),
    ]
}

/// Plays `event` on Ana's and Ben's replicas.
pub(crate) fn play(ana: &mut Replica, ben: &mut Replica, event: &Event) {
    match event {
        Event::Exchange => exchange(ana, ben),
        Event::Edit {
            by_ana,
            position,
            length,
            typed,
        } => {
            let (replica, author) = if *by_ana { (ana, HER) } else { (ben, HIM) };
            let edit = lower(replica, *position, *length, typed);
            make(replica, author, edit);
        }
        Event::Undo { by_ana } => {
            let (replica, author) = if *by_ana { (ana, HER) } else { (ben, HIM) };
            // Nothing to undo, or a unit refused, is no failure here: the next event goes on.
            let _undone = replica.undo(author, 0, &Branch::Main, &AllowAll);
        }
    }
}

/// What an edit lowers into on `replica`, positions read from what it shows, as the kernel's convergence harness
/// lowers it.
fn lower(replica: &Replica, position: usize, length: usize, typed: &str) -> Vec<Primitive> {
    let shown = body(replica);
    let position = position % (shown.len() + 1);
    let after = position.checked_sub(1).and_then(|before| shown.id_at(before));
    let ranges: Vec<DotRange> = (position..(position + length).min(shown.len()))
        .filter_map(|at| shown.id_at(at))
        .map(DotRange::of)
        .collect();
    vec![
        Primitive::Delete {
            sequence: key(),
            ranges,
        },
        insert(after, typed),
    ]
}

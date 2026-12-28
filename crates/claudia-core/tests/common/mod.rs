//! What the tests of the replication layer share: a toy payload, so that every feature of the layer is tested without
//! app code, a few opening ids, and the creating step of the document they work in (D3055).

use std::num::NonZeroU32;

use claudia_core::replication::{AllowAll, AuthorId, History, OpeningId, Payload, Rights, Step};

/// A payload that is only its span: the number of dots its step uses, as an insert of that many characters would.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Toy(pub NonZeroU32);

impl Payload for Toy {
    fn span(&self) -> NonZeroU32 {
        self.0
    }
}

/// A toy payload that uses `span` dots.
///
/// # Panics
///
/// When `span` is 0.
#[must_use]
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a panic is the failure wanted"
)]
pub(crate) fn toy(span: u32) -> Toy {
    Toy(NonZeroU32::new(span).unwrap())
}

/// The opening of Ana's replica of the test document (D3074).
pub(crate) const ANA: OpeningId = OpeningId::from_random(0xa11a);
/// The opening of Ben's replica.
pub(crate) const BEN: OpeningId = OpeningId::from_random(0xbe11);
/// The opening of Cem's replica.
pub(crate) const CEM: OpeningId = OpeningId::from_random(0xce11);

/// An author for the tests.
pub(crate) const AUTHOR: AuthorId = AuthorId(7);

/// The opening the test document was created in: none of the tests' own, so that their dots count from 1.
const CREATED_ON: OpeningId = OpeningId::from_random(0xd0c);

/// The creating step of the test document (D3055): a step of one dot, after nothing.
#[must_use]
pub(crate) fn creating_step() -> Step<Toy> {
    History::new(CREATED_ON).make(AUTHOR, 0, toy(1), &AllowAll).clone()
}

/// An empty history opened as `opening` that has received the creating step: a replica of the test document starts so.
#[must_use]
pub(crate) fn document(opening: OpeningId) -> History<Toy> {
    let mut history = History::new(opening);
    history.receive(creating_step(), &AllowAll);
    history
}

/// The steps of `history` made in its own opening, in order: all but those received.
#[must_use]
pub(crate) fn own(history: &History<Toy>) -> Vec<Step<Toy>> {
    history
        .steps()
        .iter()
        .filter(|step| step.id.opening == history.opening())
        .cloned()
        .collect()
}

/// A history opened as `opening` of the test document with `spans.len()` steps of its own, one after the other, using
/// `spans` dots each.
#[must_use]
pub(crate) fn typed(opening: OpeningId, spans: &[u32]) -> History<Toy> {
    let mut history = document(opening);
    for &span in spans {
        history.make(AUTHOR, 1_700_000_000, toy(span), &AllowAll);
    }
    history
}

/// The rights check of a test: it refuses every step whose payload uses exactly `self.0` dots.
pub(crate) struct RefuseSpan(pub u32);

impl Rights<Toy> for RefuseSpan {
    fn allows(&self, step: &Step<Toy>) -> bool {
        step.payload.0.get() != self.0
    }

    fn allows_lock(&self, _entry: &claudia_core::replication::LockEntry) -> bool {
        true
    }
}

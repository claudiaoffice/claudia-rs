//! What the tests of the replication layer share: a toy payload, so that every feature of the layer is tested without
//! app code, a few device ids, and the creating step of the document they work in (D3055).

use std::num::NonZeroU32;

use claudia_core::replication::{AllowAll, AuthorId, DeviceId, History, Payload, Rights, Step};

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

/// Ana's device in the document of the tests.
pub(crate) const ANA: DeviceId = DeviceId::from_random(0xa11a);
/// Ben's device.
pub(crate) const BEN: DeviceId = DeviceId::from_random(0xbe11);
/// Cem's device.
pub(crate) const CEM: DeviceId = DeviceId::from_random(0xce11);

/// An author for the tests.
pub(crate) const AUTHOR: AuthorId = AuthorId(7);

/// The device the test document was created on: none of the tests' own, so that their dots count from 1.
const CREATED_ON: DeviceId = DeviceId::from_random(0xd0c);

/// The creating step of the test document (D3055): a step of one dot, after nothing.
#[must_use]
pub(crate) fn creating_step() -> Step<Toy> {
    History::new(CREATED_ON).make(AUTHOR, 0, toy(1), &AllowAll).clone()
}

/// An empty history on `device` that has received the creating step: a replica of the test document starts so.
#[must_use]
pub(crate) fn document(device: DeviceId) -> History<Toy> {
    let mut history = History::new(device);
    history.receive(creating_step(), &AllowAll);
    history
}

/// The steps of `history` made on its own device, in order: all but those received.
#[must_use]
pub(crate) fn own(history: &History<Toy>) -> Vec<Step<Toy>> {
    history
        .steps()
        .iter()
        .filter(|step| step.id.device == history.device())
        .cloned()
        .collect()
}

/// A history on `device` of the test document with `spans.len()` steps of its own, one after the other, using `spans`
/// dots each.
#[must_use]
pub(crate) fn typed(device: DeviceId, spans: &[u32]) -> History<Toy> {
    let mut history = document(device);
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
}

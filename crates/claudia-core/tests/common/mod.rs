//! What the tests of the replication layer share: a toy payload, so that every feature of the layer is tested without
//! app code, and a few device ids.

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

/// A history on `device` with `spans.len()` steps of its own, one after the other, using `spans` dots each.
#[must_use]
pub(crate) fn typed(device: DeviceId, spans: &[u32]) -> History<Toy> {
    let mut history = History::new(device);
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

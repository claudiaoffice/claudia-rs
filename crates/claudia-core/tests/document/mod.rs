//! The document the tests work in (D3055): created on a device of its own, so that every replica of a test starts
//! empty and receives its creating step first, as every replica but the one it was created on does.
#![expect(
    clippy::expect_used,
    reason = "helpers of the tests, where a failing store or a refused creating step is the failure wanted"
)]

use std::fmt::Debug;

use claudia_core::replication::{AllowAll, AuthorId, OpeningId, Primitives, Replica, Rights, Step};
use claudia_core::storage::Store;

/// The opening the test document was created in: none of the tests' own, so that their dots count from 1.
const CREATED_ON: OpeningId = OpeningId::from_random(0xd0c);

/// The creating step of the test document. It holds nothing, so that the texts of the tests start empty; what a new
/// document holds is the domain's.
pub(crate) fn creating_step() -> Step<Primitives> {
    Replica::new(CREATED_ON)
        .create(AuthorId(0), 0, Primitives::default(), &AllowAll)
        .expect("an empty replica creates a document")
        .clone()
}

/// An empty replica opened as `opening` that has received the creating step: a replica of the test document.
pub(crate) fn replica(opening: OpeningId) -> Replica {
    let mut replica = Replica::new(opening);
    receive_document(&mut replica, &AllowAll);
    replica
}

/// `replica` receives the creating step, checked by `rights`.
pub(crate) fn receive_document<S: Store<Error: Debug>>(replica: &mut Replica<S>, rights: &impl Rights<Primitives>) {
    replica
        .receive(creating_step(), rights)
        .expect("the store keeps the creating step");
}

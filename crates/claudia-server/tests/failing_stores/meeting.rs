//! A store that fails while a device is apart, and as it meets another again (D3093, D3120): the document closes, and what was
//! written apart is where it was.

use claudia_core::storage::{MemoryStore, Store};
use claudia_encrypt::DeviceId;
use claudia_server::host::{DocumentHost, Have, HostNow, RequestToken, TextEdit, ToPeer};
use claudia_server::program::PlaceBranch;

use super::failing_store::{FailingStore, Then, kept};
use super::{LETTER, NOW, Scratch, opened, steps_in};

/// A connection to the other device.
const SOMEBODY: ToPeer = ToPeer {
    device: DeviceId([1; 32]),
    replaces_one: false,
};

/// A device that met another and went apart, on which somebody is typing; and what the other had as they parted. Its store
/// takes `succeed` steps more.
fn typing_apart(scratch: &Scratch, succeed: usize) -> (DocumentHost<FailingStore>, Have) {
    let mut held = MemoryStore::default();
    kept(held.append(steps_in(LETTER, &[]).remove(0)));
    let mut store = FailingStore::holding(held);
    store.fails_after(succeed, Then::Fail);
    let mut host = opened(scratch, store);
    let window = host.attach(NOW).unwrap().0.window;
    let theirs = host.have();
    let (connection, ..) = host.attach_connection(SOMEBODY, NOW);
    host.keep_first_have(connection, theirs.clone());
    host.caught_up_received(connection, NOW);
    host.detach_connection(connection);
    host.device_apart(NOW);
    assert!(host.is_apart());
    let edit = TextEdit {
        after: None,
        remove: None,
        text: "Oh ".to_owned(),
    };
    let (done, _) = host.replace_text(window, RequestToken("1".to_owned()), edit, NOW);
    assert!(done.is_ok(), "{done:?}");
    (host, theirs)
}

#[test]
fn typing_that_cannot_be_stored_as_a_connection_comes_closes_the_document() {
    let scratch = Scratch::new("apart-typing-fails");
    let (mut host, _) = typing_apart(&scratch, 0);
    host.attach_connection(SOMEBODY, NOW);
    assert!(host.store_failed() && host.is_apart());
}

/// The branch still waits to be merged, by the place kept beside the document, so the next start merges it.
#[test]
fn a_merge_that_cannot_be_stored_closes_the_document_and_waits_for_the_next_start() {
    let scratch = Scratch::new("apart-merge-fails");
    let (mut host, theirs) = typing_apart(&scratch, 1);
    let (connection, ..) = host.attach_connection(SOMEBODY, NOW);
    host.keep_first_have(connection, theirs);
    assert!(!host.store_failed(), "what was typed is stored");
    let met = host.caught_up_received(connection, HostNow { wall_seconds: 1 });
    assert!(host.store_failed());
    assert!(met.made.is_empty(), "{:?}", met.made);
    let place = scratch.folder().place_of(host.user().unwrap()).unwrap();
    assert!(matches!(place.branch, PlaceBranch::Merging { .. }), "{place:?}");
}

//! Main's fingerprint of a document, read from its document host for the debug route (Taiga #1049, D3100): only of a
//! document whose document host runs, never starting one, and never in the way of the windows.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod common;

use claudia_core::replication::{AllowAll, AuthorId, Key, OpeningId, Primitive, Primitives, Replica};
use claudia_core::storage::SealedStep;
use claudia_server::Error;
use claudia_server::documents::Documents;
use claudia_server::host::{MainFingerprint, WindowEvent};
use claudia_server::program::DataFolder;
use common::Scratch;

fn documents(scratch: &Scratch) -> Documents {
    Documents::new(DataFolder::lock(scratch.path()).unwrap())
}

/// The creating step of another device's document, which types `text`, and that device's main fingerprint after it.
fn created_by_a_peer(text: &str) -> (SealedStep, MainFingerprint) {
    let mut peer = Replica::new(OpeningId::from_random(77));
    let typing = Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("text"),
        after: None,
        text: text.to_owned(),
    }]);
    let step = SealedStep::seal(peer.create(AuthorId(7), 0, typing, &AllowAll).unwrap());
    (step, MainFingerprint::of(&peer))
}

#[tokio::test]
async fn main_fingerprint_is_read_from_the_document_host() {
    let scratch = Scratch::new("fingerprint");
    let documents = documents(&scratch);
    let mut window = documents.attach_window("letter").await.unwrap();
    let empty = documents.main_fingerprint("letter").await.unwrap();
    assert_eq!(empty.heads, []);
    let (step, peers) = created_by_a_peer("hello");
    assert!(documents.connection("letter").unwrap().receive(step.clone()).await);
    let delivered = WindowEvent::StepsDeliveredInterim { steps: vec![step.id] };
    assert_eq!(window.next_event().await, Some(delivered));
    let fingerprint = documents.main_fingerprint("letter").await.unwrap();
    assert_eq!(fingerprint, peers);
    assert_eq!(fingerprint.texts[0].text, "hello");
}

#[tokio::test]
async fn a_document_without_a_running_document_host_has_no_fingerprint_and_gets_no_folder() {
    let scratch = Scratch::new("no-fingerprint");
    let documents = documents(&scratch);
    assert!(documents.main_fingerprint("letter").await.is_none());
    assert!(documents.main_fingerprint("../elsewhere").await.is_none());
    assert!(!scratch.path().join("documents").join("letter").exists());
    drop(documents.attach_window("memo").await.unwrap());
    documents.stop().await;
    assert!(documents.main_fingerprint("memo").await.is_none());
}

/// A document host that could not open its document waits for the first window to tell it why: a fingerprint asked
/// first has none, and does not keep the window from being told.
#[tokio::test]
async fn a_document_that_could_not_be_opened_has_no_fingerprint_and_its_window_is_still_told_why() {
    let scratch = Scratch::new("fingerprint-refused");
    let folder = scratch.path().join("documents").join("letter");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("document.jsonl"), "").unwrap();
    std::fs::write(folder.join("author.toml"), "format = 1\nauthor = \"12\"\n").unwrap();
    let documents = documents(&scratch);
    documents.open_all().unwrap();
    assert!(documents.main_fingerprint("letter").await.is_none());
    let refused = documents.attach_window("letter").await;
    assert!(matches!(refused, Err(Error::Corrupt { .. })), "{refused:?}");
}

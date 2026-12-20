//! Main's fingerprint of a document, read from its document host for the debug route (Taiga #1049, D3100): only of a
//! document whose document host runs, never starting one, and never in the way of the windows.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod common;
mod empty_document;

use claudia_core::replication::{
    AllowAll, AuthorId, Dot, Key, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica,
};
use claudia_core::storage::SealedStep;
use claudia_server::Error;
use claudia_server::documents::Documents;
use claudia_server::host::{MainFingerprint, ShownChunk, ShownTextOperation, WindowCharId, WindowEvent};
use claudia_server::program::{DataFolder, DocumentId};
use common::Scratch;

/// The document "letter": named by the creating step another device makes in these tests, its opening 77 (D3110).
const LETTER: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x4d),
    counter: 1,
});
/// The document "memo", which is empty: named by an id no creating step here makes (D3110).
const MEMO: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0xe0),
    counter: 1,
});

fn documents(scratch: &Scratch) -> Documents {
    Documents::new(DataFolder::lock(scratch.path()).unwrap())
}

/// The creating step of another device's document, which types `text`, and that device's main fingerprint after it.
fn created_by_a_peer(text: &str) -> (SealedStep, MainFingerprint) {
    let mut peer = Replica::new(OpeningId::from_random(77));
    let typing = Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("text"),
        after: None,
        text: format!("{PARAGRAPH_BREAK}{text}"),
    }]);
    let step = SealedStep::seal(peer.create(AuthorId(7), 0, typing, &AllowAll).unwrap());
    (step, MainFingerprint::of(&peer))
}

#[tokio::test]
async fn main_fingerprint_is_read_from_the_document_host() {
    let scratch = Scratch::new("fingerprint");
    empty_document::make(scratch.path(), LETTER);
    let documents = documents(&scratch);
    let mut window = documents.attach_window(LETTER).await.unwrap();
    let empty = documents.debug_fingerprint(LETTER).await.unwrap();
    assert_eq!(empty.heads, []);
    let (step, peers) = created_by_a_peer("hello");
    assert!(documents.connection(LETTER).unwrap().receive(step.clone()).await);
    let after_break = Dot {
        counter: step.id.counter + 1,
        ..step.id
    };
    let delivered = WindowEvent::Text {
        cause: None,
        operations: vec![
            ShownTextOperation::ParagraphBreak {
                after: None,
                paragraph: step.id,
            },
            ShownTextOperation::Insert {
                after: Some(WindowCharId::Real(step.id)),
                chunk: ShownChunk {
                    first: WindowCharId::Real(after_break),
                    text: "hello".to_owned(),
                },
            },
        ],
    };
    assert_eq!(window.next_event().await, Some(delivered));
    let fingerprint = documents.debug_fingerprint(LETTER).await.unwrap();
    assert_eq!(fingerprint, peers);
    assert_eq!(fingerprint.texts[0].text, format!("{PARAGRAPH_BREAK}hello"));
}

#[tokio::test]
async fn a_document_without_a_running_document_host_has_no_fingerprint_and_gets_no_folder() {
    let scratch = Scratch::new("no-fingerprint");
    let documents = documents(&scratch);
    assert!(documents.debug_fingerprint(LETTER).await.is_none());
    assert!(!scratch.path().join("documents").join(LETTER.to_string()).exists());
    empty_document::make(scratch.path(), MEMO);
    drop(documents.attach_window(MEMO).await.unwrap());
    documents.stop().await;
    assert!(documents.debug_fingerprint(MEMO).await.is_none());
}

/// A document that could not be opened has no fingerprint, and asking for one does not keep the next window from
/// being told why.
#[tokio::test]
async fn a_document_that_could_not_be_opened_has_no_fingerprint_and_its_window_is_still_told_why() {
    let scratch = Scratch::new("fingerprint-refused");
    let folder = scratch.path().join("documents").join(LETTER.to_string());
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("document.jsonl"), "").unwrap();
    std::fs::write(folder.join("author.toml"), "format = 1\nauthor = \"12\"\n").unwrap();
    let documents = documents(&scratch);
    documents.open_all().unwrap();
    assert!(documents.debug_fingerprint(LETTER).await.is_none());
    let refused = documents.attach_window(LETTER).await;
    assert!(matches!(refused, Err(Error::Document(_))), "{refused:?}");
}

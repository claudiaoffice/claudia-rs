//! Creating a document on one device and opening it again (Taiga #1046): creating makes the document's creating step,
//! which names it and main and holds its first paragraph break (D3055, D3045); opening replays its file; and the
//! welcome tells a window what is there and who is on it.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod common;

use claudia_composes::{Paragraph, TextChunk};
use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, DotRange, Key, OpeningId, Primitive, Primitives, Replica,
};
use claudia_core::storage::MemoryStore;
use claudia_document_file::JsonLinesStore;
use claudia_server::Error;
use claudia_server::documents::Documents;
use claudia_server::host::{PresentAuthor, TextLock};
use claudia_server::program::{DataFolder, DocumentFolder, DocumentId};
use common::Scratch;

fn documents(scratch: &Scratch) -> Documents {
    Documents::new(DataFolder::lock(scratch.path()).unwrap())
}

/// The paragraphs of a new document: its first paragraph break, named by the creating step, and nothing after it.
fn new_document(window: &claudia_server::host::AttachedWindow) -> Vec<Paragraph> {
    vec![Paragraph {
        id: window.document().creating_step(),
        chunks: Vec::new(),
    }]
}

#[tokio::test]
async fn a_document_created_is_named_by_its_creating_step_and_holds_its_first_paragraph_break() {
    let scratch = Scratch::new("create");
    let documents = documents(&scratch);
    let window = documents.create().await.unwrap();
    let id = window.document();
    assert_eq!(id.creating_step().counter, 1);
    assert_eq!(window.welcome().paragraphs, new_document(&window));
    let folder = scratch.path().join("documents").join(id.to_string());
    assert!(folder.join("document.jsonl").is_file());
    assert_eq!(documents.data().document_ids().unwrap(), [id.to_string()]);
    documents.stop().await;
}

/// Types `text` after the first paragraph break of the document `id`, as another opening, while no program has it
/// open: what a peer's step would leave in the file. Returns that opening.
fn typed_while_stopped(scratch: &Scratch, id: DocumentId, text: &str) -> OpeningId {
    let folder = scratch.path().join("documents").join(id.to_string());
    let store = JsonLinesStore::open(folder.join("document.jsonl"), folder.join("session")).unwrap();
    let opening = OpeningId::from_random(0x5eed);
    let mut replica = Replica::open(opening, store, &AllowAll).unwrap();
    let creating = &replica.history().steps()[0];
    assert_eq!(creating.id, id.creating_step());
    // Made by the clock: after 2023, whatever the machine's date.
    assert!(creating.time > 1_700_000_000);
    let typing = Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("text"),
        after: Some(id.creating_step()),
        text: text.to_owned(),
    }]);
    replica.make(AuthorId(0x5eed), 0, typing, &AllowAll).unwrap();
    opening
}

/// Creates a document in a program of its own, which then stops, and returns its id.
async fn created_and_stopped(scratch: &Scratch) -> DocumentId {
    let documents = documents(scratch);
    let id = documents.create().await.unwrap().document();
    documents.stop().await;
    id
}

/// Must not break: E18.2. The key risk of creating and opening: a document created on a device must open again after
/// the program stops and starts, under the same id and with what its file holds (Taiga #1046).
#[tokio::test]
async fn must_not_break_a_document_created_opens_again_after_a_restart_with_its_id_and_text() {
    let scratch = Scratch::new("create-restart");
    let id = created_and_stopped(&scratch).await;
    let peer = typed_while_stopped(&scratch, id, "hello");
    let documents = documents(&scratch);
    documents.open_all().unwrap();
    let window = documents.attach_window(&id.to_string()).await.unwrap();
    assert_eq!(window.document(), id);
    let hello = TextChunk {
        first: Dot {
            opening: peer,
            counter: 1,
        },
        text: "hello".into(),
    };
    assert_eq!(
        window.welcome().paragraphs,
        [Paragraph {
            id: id.creating_step(),
            chunks: vec![hello],
        }]
    );
    documents.stop().await;
}

#[tokio::test]
async fn a_window_on_a_document_already_open_is_told_its_text_and_every_window_on_it() {
    let scratch = Scratch::new("create-second-window");
    let documents = documents(&scratch);
    let first = documents.create().await.unwrap();
    let id = first.document();
    let second = documents.attach_window(&id.to_string()).await.unwrap();
    assert_eq!(second.document(), id);
    assert_eq!(second.welcome().paragraphs, new_document(&second));
    let folder = DocumentFolder::open(scratch.path().join("documents").join(id.to_string())).unwrap();
    let present = PresentAuthor {
        author: folder.author(),
        // The document host that created the document serves it: the creating opening.
        opening: id.creating_step().opening,
        windows: vec![first.id()],
    };
    assert_eq!(first.welcome().present, std::slice::from_ref(&present));
    let both = PresentAuthor {
        windows: vec![first.id(), second.id()],
        ..present
    };
    assert_eq!(second.welcome().present, [both]);
    assert_eq!(second.welcome().locks, []);
    assert!(!second.welcome().connected);
    documents.stop().await;
}

#[tokio::test]
async fn a_window_is_told_the_locks_on_the_text() {
    let scratch = Scratch::new("create-locks");
    let id = created_and_stopped(&scratch).await;
    let folder = scratch.path().join("documents").join(id.to_string());
    let store = JsonLinesStore::open(folder.join("document.jsonl"), folder.join("session")).unwrap();
    let mut replica = Replica::open(OpeningId::from_random(0xc1a1), store, &AllowAll).unwrap();
    let held = vec![DotRange::of(id.creating_step())];
    let claim = replica
        .claim(AuthorId(0xc1a1), 0, &Branch::Main, held.clone())
        .unwrap()
        .id;
    drop(replica);
    let documents = documents(&scratch);
    let window = documents.attach_window(&id.to_string()).await.unwrap();
    let lock = TextLock {
        claim,
        author: AuthorId(0xc1a1),
        ranges: held,
    };
    assert_eq!(window.welcome().locks, [lock]);
    documents.stop().await;
}

/// A folder named anew must not serve its document under another id, which peers ask for it by (D3161).
#[tokio::test]
async fn a_document_whose_folder_names_another_document_is_refused() {
    let scratch = Scratch::new("create-renamed");
    let id = created_and_stopped(&scratch).await;
    let documents_folder = scratch.path().join("documents");
    let other = "0123456789abcdef-1";
    std::fs::rename(documents_folder.join(id.to_string()), documents_folder.join(other)).unwrap();
    let documents = documents(&scratch);
    let refused = documents.attach_window(other).await.unwrap_err();
    assert!(refused.to_string().contains("holds another document"), "{refused}");
    // Refused before anything was written in its name: its opening is off the list again.
    let folder = DocumentFolder::open(documents_folder.join(other)).unwrap();
    assert_eq!(folder.not_closed_cleanly(), []);
}

#[tokio::test]
async fn a_document_that_cannot_be_created_leaves_no_folder() {
    let scratch = Scratch::new("create-fails");
    let data = DataFolder::lock(scratch.path()).unwrap();
    let documents = Documents::<MemoryStore>::with_stores(data, |_| Err(Error::StoreFailed));
    assert!(documents.create().await.is_err());
    let made: Vec<_> = std::fs::read_dir(scratch.path().join("documents")).unwrap().collect();
    assert!(made.is_empty(), "{made:?}");
    documents.stop().await;
}

#[tokio::test]
async fn no_document_is_created_once_the_program_stops() {
    let scratch = Scratch::new("create-stopping");
    let documents = documents(&scratch);
    documents.stop().await;
    assert!(matches!(documents.create().await, Err(Error::Stopping)));
    assert!(!scratch.path().join("documents").exists());
}

/// A document whose create stopped between the store's first line and the creating step, as a crash leaves it: its
/// folder named by the creating opening's first dot, that opening on the folder's list of openings not closed
/// cleanly, and a file with no step in it (D3112).
fn half_made(scratch: &Scratch) -> DocumentId {
    let making = scratch.path().join("making");
    let mut folder = DocumentFolder::open(&making).unwrap();
    folder.add_this_opening().unwrap();
    drop(JsonLinesStore::open(folder.file(), folder.session()).unwrap());
    let id = DocumentId::of_creating_step(Dot {
        opening: folder.opening(),
        counter: 1,
    });
    let documents_folder = scratch.path().join("documents");
    std::fs::create_dir_all(&documents_folder).unwrap();
    std::fs::rename(making, documents_folder.join(id.to_string())).unwrap();
    id
}

/// Must not break: E18.2. The key risk of creating in place: a document whose create did not finish must never be
/// served as a document, which would have no first paragraph break and no creating step to name it (D3112).
#[tokio::test]
async fn must_not_break_a_document_whose_create_did_not_finish_is_refused_at_the_next_start() {
    let scratch = Scratch::new("create-half-made");
    let id = half_made(&scratch);
    let documents = documents(&scratch);
    documents.open_all().unwrap();
    let refused = documents.attach_window(&id.to_string()).await.unwrap_err();
    assert!(refused.to_string().contains("was not finished"), "{refused}");
    documents.stop().await;
}

/// An empty document's file whose folder lists another opening is no unfinished create: a first replica that
/// crashed (Taiga #1062) leaves one, and the tests of the document host open such files.
#[tokio::test]
async fn an_empty_document_that_no_create_left_opens() {
    let scratch = Scratch::new("create-empty-not-half-made");
    let id = half_made(&scratch);
    let other = "00000000000000e0-1";
    let documents_folder = scratch.path().join("documents");
    std::fs::rename(documents_folder.join(id.to_string()), documents_folder.join(other)).unwrap();
    let documents = documents(&scratch);
    let window = documents.attach_window(other).await.unwrap();
    assert_eq!(window.welcome().paragraphs, []);
    documents.stop().await;
}

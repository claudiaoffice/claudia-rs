//! Opening a document over a store that fails, panics or is slow: the list of openings not closed cleanly, and a
//! document that cannot be opened.

use claudia_core::storage::{MemoryStore, Store};
use claudia_server::Error;
use claudia_server::documents::Documents;
use claudia_server::host::DocumentHost;
use claudia_server::program::{DataFolder, Settings};

use super::failing_store::{FailingStore, kept};
use super::{LETTER, NOW, SLOW, Scratch, data_with_documents, empty_document, shows, steps_of_a_peer};

#[test]
fn the_opening_is_on_the_list_before_the_store_is_opened() {
    let scratch = Scratch::new("listed-first");
    let mut opening = None;
    let mut listed_then = Vec::new();
    let _host = DocumentHost::open(scratch.folder(), &Settings::default(), NOW, |folder| {
        opening = Some(folder.opening());
        listed_then = scratch.listed();
        Ok(FailingStore::default())
    })
    .unwrap();
    assert_eq!(listed_then, [opening.unwrap()]);
    assert_eq!(scratch.listed(), [opening.unwrap()]);
}

#[test]
fn a_store_that_cannot_be_opened_leaves_the_list_as_it_was() {
    let scratch = Scratch::new("store-refused");
    let refused = DocumentHost::<FailingStore>::open(scratch.folder(), &Settings::default(), NOW, |_| {
        Err(Error::NotADocumentId)
    });
    assert!(matches!(refused, Err(Error::NotADocumentId)));
    assert_eq!(scratch.listed(), []);
}

#[test]
fn a_replica_that_cannot_be_opened_is_said_and_leaves_the_list_as_it_was() {
    let scratch = Scratch::new("replica-refused");
    let mut store = MemoryStore::default();
    // A step stored without the steps it follows cannot be replayed.
    let second = steps_of_a_peer(&["hello"]).pop().unwrap();
    kept(store.append(second));
    let refused = DocumentHost::open(scratch.folder(), &Settings::default(), NOW, |_| Ok(store));
    assert!(matches!(refused, Err(Error::Document(_))), "{refused:?}");
    assert_eq!(scratch.listed(), []);
}

/// How often the store that cannot be opened was tried.
static TRIED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[tokio::test]
async fn a_document_that_cannot_be_opened_is_refused_to_every_request_until_the_program_restarts() {
    let scratch = Scratch::new("no-store");
    let data = scratch.0.join("data");
    std::fs::create_dir_all(data.join("documents").join(LETTER.to_string())).unwrap();
    std::fs::write(
        data.join("documents").join(LETTER.to_string()).join("document.jsonl"),
        "",
    )
    .unwrap();
    let documents: Documents<FailingStore> = Documents::with_stores(DataFolder::lock(&data).unwrap(), |_| {
        TRIED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Err(Error::Document("the disk is gone".into()))
    });
    documents.open_all().unwrap();
    let (ana, ben) = tokio::join!(documents.attach_window(LETTER), documents.attach_window(LETTER));
    let later = documents.attach_window(LETTER).await;
    for refused in [ana, ben, later] {
        let Err(Error::Document(reason)) = refused else {
            panic!("not refused: {refused:?}");
        };
        assert!(reason.to_string().contains("the disk is gone"), "{reason}");
    }
    // Refused, the document has no document host a request of any other kind could reach.
    assert!(documents.connection(LETTER).is_none());
    assert_eq!(TRIED.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_document_host_that_panics_as_it_opens_is_said_to_the_window_and_not_started_again_and_again() {
    let scratch = Scratch::new("panics-opening");
    let documents: Documents<FailingStore> = Documents::with_stores(data_with_documents(&scratch), |_| {
        panic!("the store panics as it opens, as the test wants")
    });
    let refused = documents.attach_window(LETTER).await;
    assert!(matches!(refused, Err(Error::DocumentHostEnded)), "{refused:?}");
}

/// Where the store of the document SLOW waits as it opens, until the test has been served by another document.
static SLOW_OPENING: std::sync::Barrier = std::sync::Barrier::new(2);

/// Must not break: E18.2. Opening reads a document's whole file: on a runtime thread, a large document would hold up
/// every other document (coding standards §14).
#[tokio::test]
async fn must_not_break_a_document_slow_to_open_holds_up_no_other() {
    let scratch = Scratch::new("slow-opening");
    let data = data_with_documents(&scratch);
    empty_document::make(&scratch.0.join("data"), SLOW);
    let documents: Documents<FailingStore> = Documents::with_stores(data, |folder| {
        let document = folder
            .file()
            .parent()
            .and_then(std::path::Path::file_name)
            .map(ToOwned::to_owned);
        if document.as_deref() == Some(std::ffi::OsStr::new(&SLOW.to_string())) {
            SLOW_OPENING.wait();
        }
        Ok(FailingStore::default())
    });
    let slow = documents.attach_window(SLOW);
    let letter = async {
        let mut window = documents.attach_window(LETTER).await.unwrap();
        let step = steps_of_a_peer(&[]).remove(0);
        documents.connection(LETTER).unwrap().receive(step.clone()).await;
        assert!(shows(window.next_event().await.as_ref(), "c"));
        SLOW_OPENING.wait();
    };
    let (slow, ()) = tokio::join!(slow, letter);
    assert!(slow.is_ok());
}

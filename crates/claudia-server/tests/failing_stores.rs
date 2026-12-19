//! The document host over a store that fails or panics (D3081, D3090, D3091, Taiga #1043): first its core, without a
//! runtime (the opening sequence and the list of openings not closed cleanly, attaching and detaching windows, what
//! goes to which window when steps come); then whole document hosts, where a panic stays in its document.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use claudia_core::replication::{AllowAll, AuthorId, Key, OpeningId, Primitive, Primitives, Replica};
use claudia_core::storage::{MemoryStore, SealedStep, Store};

mod empty_document;
mod failing_store;

use claudia_server::Error;
use claudia_server::documents::Documents;
use claudia_server::host::{DocumentHost, HostNow, WindowEvent};

/// The time the document host is told: none of these tests waits for one.
const NOW: HostNow = HostNow { wall_seconds: 0 };
use claudia_server::program::{DataFolder, DocumentFolder};
use failing_store::{FailingStore, Then, kept};

/// The document "letter": named by the creating step another device makes in these tests, its opening 77 (D3110).
const LETTER: &str = "000000000000004d-1";
/// The document "memo", which is empty: named by an id no creating step here makes (D3110).
const MEMO: &str = "00000000000000e0-1";
/// The document "slow", which is empty (D3110).
const SLOW: &str = "0000000000000510-1";

/// A folder of its own for one test, deleted when the test ends.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir()
            .join("claudia-server-tests")
            .join(format!("{}-core-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    fn folder(&self) -> DocumentFolder {
        DocumentFolder::open(&self.0).unwrap()
    }

    /// The openings not closed cleanly, as the folder's file lists them now.
    fn listed(&self) -> Vec<OpeningId> {
        self.folder().not_closed_cleanly().to_vec()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn typing(text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("text"),
        after: None,
        text: text.to_owned(),
    }])
}

/// Steps another device made, sealed as they come over a connection: the creating step, then one step for each of `texts`.
fn steps_of_a_peer(texts: &[&str]) -> Vec<SealedStep> {
    let mut peer = Replica::new(OpeningId::from_random(77));
    let author = AuthorId(7);
    let mut steps = vec![
        peer.create(author, 0, Primitives::default(), &AllowAll)
            .unwrap()
            .clone(),
    ];
    for text in texts {
        steps.push(peer.make(author, 0, typing(text), &AllowAll).unwrap().clone());
    }
    steps.iter().map(SealedStep::seal).collect()
}

fn opened(scratch: &Scratch, store: FailingStore) -> DocumentHost<FailingStore> {
    DocumentHost::open(scratch.folder(), |_| Ok(store)).unwrap()
}

#[test]
fn the_opening_is_on_the_list_before_the_store_is_opened() {
    let scratch = Scratch::new("listed-first");
    let mut opening = None;
    let mut listed_then = Vec::new();
    let _host = DocumentHost::open(scratch.folder(), |folder| {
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
    let refused = DocumentHost::<FailingStore>::open(scratch.folder(), |_| Err(Error::NotADocumentId));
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
    let refused = DocumentHost::open(scratch.folder(), |_| Ok(store));
    assert!(matches!(refused, Err(Error::Document(_))), "{refused:?}");
    assert_eq!(scratch.listed(), []);
}

#[test]
fn a_clean_close_takes_the_opening_off_the_list() {
    let scratch = Scratch::new("clean-close");
    let mut host = opened(&scratch, FailingStore::default());
    for step in steps_of_a_peer(&["hello"]) {
        host.receive(&step);
    }
    assert!(!host.close(NOW).store_failed, "no write failed");
    assert_eq!(scratch.listed(), []);
}

#[test]
fn a_close_after_failed_writes_leaves_the_opening_on_the_list() {
    let scratch = Scratch::new("failed-close");
    let mut host = opened(&scratch, FailingStore::after(1, Then::Fail));
    let opening = scratch.listed()[0];
    for step in steps_of_a_peer(&["hello", "world"]) {
        host.receive(&step);
    }
    assert!(host.close(NOW).store_failed, "a write failed");
    assert_eq!(scratch.listed(), [opening]);
}

/// Closing ends the live session, whose result is a write: when it fails, the document closes as after any failed
/// write (D3093), and the opening stays on the list.
#[test]
fn a_close_whose_session_result_cannot_be_written_says_the_store_failed() {
    let scratch = Scratch::new("failed-close-session");
    let mut host = opened(&scratch, FailingStore::after(2, Then::Fail));
    let opening = scratch.listed()[0];
    for step in steps_of_a_peer(&["hello"]) {
        host.receive(&step);
    }
    let window = host.attach().window;
    let edit = claudia_server::host::TextEdit {
        after: None,
        remove: None,
        text: "!".to_owned(),
    };
    assert!(
        host.replace_text(window, edit, NOW).0.is_ok(),
        "the session is saved, not appended"
    );
    assert!(host.close(NOW).store_failed, "the result could not be appended");
    assert_eq!(scratch.listed(), [opening]);
}

#[test]
fn an_attached_window_is_told_what_is_there() {
    let scratch = Scratch::new("attached");
    let mut host = opened(&scratch, FailingStore::default());
    let steps = steps_of_a_peer(&["hello"]);
    host.receive(&steps[0].clone());
    let attached = host.attach();
    assert!(attached.version_vector.contains(steps[0].id));
    assert!(!attached.version_vector.contains(steps[1].id));
}

#[test]
fn what_is_delivered_goes_to_every_window_attached() {
    let scratch = Scratch::new("fan-out");
    let mut host = opened(&scratch, FailingStore::default());
    let ana = host.attach().window;
    let ben = host.attach().window;
    let step = steps_of_a_peer(&[]).remove(0);
    let events = host.receive(&step.clone());
    let delivered = WindowEvent::StepsDeliveredInterim { steps: vec![step.id] };
    assert_eq!(events, [(ana, delivered.clone()), (ben, delivered)]);
}

#[test]
fn a_detached_window_is_sent_nothing_more() {
    let scratch = Scratch::new("detached");
    let mut host = opened(&scratch, FailingStore::default());
    let ana = host.attach().window;
    let ben = host.attach().window;
    assert_ne!(ana, ben);
    host.detach(ana, NOW);
    let steps = steps_of_a_peer(&["hello"]);
    let events = host.receive(&steps[0].clone());
    assert_eq!(
        events,
        [(
            ben,
            WindowEvent::StepsDeliveredInterim {
                steps: vec![steps[0].id]
            }
        )]
    );
    host.detach(ben, NOW);
    host.detach(ben, NOW);
    assert_eq!(host.receive(&steps[1].clone()), []);
}

#[test]
fn only_what_was_stored_is_passed_on_when_a_receive_fails_part_way() {
    let scratch = Scratch::new("part-way");
    let mut host = opened(&scratch, FailingStore::after(2, Then::Fail));
    let window = host.attach().window;
    let steps = steps_of_a_peer(&["a", "b"]);
    // The last two wait for the creating step; its arrival delivers it and the next, then the store fails.
    assert_eq!(host.receive(&steps[2].clone()), []);
    assert_eq!(host.receive(&steps[1].clone()), []);
    let events = host.receive(&steps[0].clone());
    assert_eq!(
        events,
        [(
            window,
            WindowEvent::StepsDeliveredInterim {
                steps: vec![steps[0].id, steps[1].id]
            }
        )]
    );
}

#[test]
fn a_step_that_cannot_be_unsealed_is_refused_and_passed_on_to_nobody() {
    let scratch = Scratch::new("unsealed");
    let mut host = opened(&scratch, FailingStore::default());
    host.attach();
    let creating = steps_of_a_peer(&[]).remove(0);
    let damaged = SealedStep {
        id: creating.id,
        bytes: vec![1, 0xff, 0xff],
    };
    assert_eq!(host.receive(&damaged), []);
    assert!(!host.attach().version_vector.contains(creating.id));
    // The step itself, sealed as it was made, is taken in after.
    assert_ne!(host.receive(&creating), []);
}

#[test]
fn a_sealed_step_whose_bytes_are_another_steps_is_refused_and_passed_on_to_nobody() {
    let scratch = Scratch::new("other-id");
    let mut host = opened(&scratch, FailingStore::default());
    host.attach();
    let steps = steps_of_a_peer(&["a"]);
    host.receive(&steps[0]);
    // Named as the creating step, it holds the next one: a peer could pass it off as either.
    let passed_off = SealedStep {
        id: steps[0].id,
        bytes: steps[1].bytes.clone(),
    };
    assert_eq!(host.receive(&passed_off), []);
    assert!(!host.attach().version_vector.contains(steps[1].id));
}

#[test]
fn a_step_delivered_before_is_passed_on_to_nobody() {
    let scratch = Scratch::new("twice");
    let mut host = opened(&scratch, FailingStore::default());
    host.attach();
    let step = steps_of_a_peer(&[]).remove(0);
    host.receive(&step.clone());
    assert_eq!(host.receive(&step), []);
}

#[test]
fn a_list_that_cannot_be_written_at_a_clean_close_keeps_the_opening_on_it() {
    let scratch = Scratch::new("unwritable");
    let host = opened(&scratch, FailingStore::default());
    let opening = scratch.listed()[0];
    // A folder where the list's temporary file goes: no file can be made there, on any system.
    std::fs::create_dir(scratch.0.join("openings.toml.tmp")).unwrap();
    host.close(NOW);
    assert_eq!(scratch.listed(), [opening]);
}

/// A data folder of the test's own, which holds the documents LETTER and MEMO.
fn data_with_documents(scratch: &Scratch) -> DataFolder {
    let data = scratch.0.join("data");
    empty_document::make(&data, LETTER);
    empty_document::make(&data, MEMO);
    DataFolder::lock(data).unwrap()
}

/// Documents whose stores, in memory and new at every opening, panic at their second append.
fn panicking(scratch: &Scratch) -> Documents<FailingStore> {
    Documents::with_stores(data_with_documents(scratch), |_| {
        Ok(FailingStore::after(1, Then::Panic))
    })
}

/// Must not break: E18.2. The key risk of one task per document: a panic in one document must close its windows and
/// leave every other document as it was, and the document must open again (coding standards §6).
#[tokio::test]
async fn must_not_break_a_panic_stays_in_its_document() {
    let scratch = Scratch::new("panic");
    let documents = panicking(&scratch);
    let mut letter = documents.attach_window(LETTER).await.unwrap();
    let mut memo = documents.attach_window(MEMO).await.unwrap();
    let steps = steps_of_a_peer(&["a"]);
    let letter_connection = documents.connection(LETTER).unwrap();
    for step in &steps {
        letter_connection.receive(step.clone()).await;
    }
    assert_eq!(
        letter.next_event().await,
        Some(WindowEvent::StepsDeliveredInterim {
            steps: vec![steps[0].id]
        })
    );
    assert_eq!(letter.next_event().await, None);

    documents.connection(MEMO).unwrap().receive(steps[0].clone()).await;
    assert_eq!(
        memo.next_event().await,
        Some(WindowEvent::StepsDeliveredInterim {
            steps: vec![steps[0].id]
        })
    );

    let mut again = documents.attach_window(LETTER).await.unwrap();
    documents.connection(LETTER).unwrap().receive(steps[0].clone()).await;
    assert_eq!(
        again.next_event().await,
        Some(WindowEvent::StepsDeliveredInterim {
            steps: vec![steps[0].id]
        })
    );
}

/// How often the store that cannot be opened was tried.
static TRIED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[tokio::test]
async fn a_document_that_cannot_be_opened_is_refused_to_every_request_until_the_program_restarts() {
    let scratch = Scratch::new("no-store");
    let data = scratch.0.join("data");
    std::fs::create_dir_all(data.join("documents").join(LETTER)).unwrap();
    std::fs::write(data.join("documents").join(LETTER).join("document.jsonl"), "").unwrap();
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

/// Must not break: E18.2. The key risk of a store that failed: a later write of the opening could land after one the
/// store lost, so the document closes, with its windows and connections, and stays closed until the program
/// restarts (D3087, D3093).
#[tokio::test]
async fn must_not_break_a_store_that_fails_closes_its_document_until_the_program_restarts() {
    let scratch = Scratch::new("store-failed");
    let documents: Documents<FailingStore> = Documents::with_stores(data_with_documents(&scratch), |_| {
        Ok(FailingStore::after(1, Then::Fail))
    });
    let mut window = documents.attach_window(LETTER).await.unwrap();
    let mut memo = documents.attach_window(MEMO).await.unwrap();
    let steps = steps_of_a_peer(&["a"]);
    let connection = documents.connection(LETTER).unwrap();
    for step in &steps {
        connection.receive(step.clone()).await;
    }
    // What was stored before the failure still goes out (D3050); then the document closes.
    assert_eq!(
        window.next_event().await,
        Some(WindowEvent::StepsDeliveredInterim {
            steps: vec![steps[0].id]
        })
    );
    assert_eq!(window.next_event().await, None);
    connection.closed().await;
    // Closed, its channel gives no connection, whether or not the watcher has marked the document yet.
    assert!(documents.connection(LETTER).is_none());
    let refused = documents.attach_window(LETTER).await;
    assert!(matches!(refused, Err(Error::StoreFailed)), "{refused:?}");
    assert!(documents.connection(LETTER).is_none());
    // The opening did not close cleanly: it stays on the list, for recovery at the restart.
    let listed = documents.data().open_document(LETTER).unwrap();
    assert_eq!(listed.not_closed_cleanly().len(), 1);

    documents.connection(MEMO).unwrap().receive(steps[0].clone()).await;
    assert_eq!(
        memo.next_event().await,
        Some(WindowEvent::StepsDeliveredInterim {
            steps: vec![steps[0].id]
        })
    );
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
        if document.as_deref() == Some(std::ffi::OsStr::new(SLOW)) {
            SLOW_OPENING.wait();
        }
        Ok(FailingStore::default())
    });
    let slow = documents.attach_window(SLOW);
    let letter = async {
        let mut window = documents.attach_window(LETTER).await.unwrap();
        let step = steps_of_a_peer(&[]).remove(0);
        documents.connection(LETTER).unwrap().receive(step.clone()).await;
        assert_eq!(
            window.next_event().await,
            Some(WindowEvent::StepsDeliveredInterim { steps: vec![step.id] })
        );
        SLOW_OPENING.wait();
    };
    let (slow, ()) = tokio::join!(slow, letter);
    assert!(slow.is_ok());
}

/// Another window takes the lock over, and the session it ends cannot be written: the edit is answered at once with
/// the document closing (D3093), and nothing more is made.
#[test]
fn a_take_over_whose_ending_cannot_be_written_closes_the_document_at_once() {
    let scratch = Scratch::new("failed-take-over");
    let mut host = opened(&scratch, FailingStore::after(2, Then::Fail));
    for step in steps_of_a_peer(&["hello"]) {
        host.receive(&step);
    }
    let (first, second) = (host.attach().window, host.attach().window);
    let edit = |text: &str| claudia_server::host::TextEdit {
        after: None,
        remove: None,
        text: text.to_owned(),
    };
    assert!(host.replace_text(first, edit("!"), NOW).0.is_ok());
    let (refused, output) = host.replace_text(second, edit("?"), NOW);
    assert_eq!(refused, Err(claudia_server::host::EditRefusal::DocumentClosing));
    assert!(host.store_failed());
    assert!(output.made.iter().all(|made| !matches!(made, claudia_server::host::MadeHere::Lock(entry) if matches!(entry.kind, claudia_core::replication::LockKind::Claim { .. }))), "no new claim: {output:?}");
    let (refused, _) = host.replace_text(first, edit("x"), NOW);
    assert_eq!(
        refused,
        Err(claudia_server::host::EditRefusal::DocumentClosing),
        "nothing more is taken in"
    );
}

/// A document host that panics as it creates its document is not started again: the folder holds the store's first
/// line but no creating step, which an open would serve as a document (D3112, Taiga #1046).
#[tokio::test]
async fn a_document_host_that_panics_as_it_creates_is_not_started_again() {
    let scratch = Scratch::new("create-panics");
    let data = DataFolder::lock(scratch.0.join("data")).unwrap();
    let documents = Documents::with_stores(data, |folder| {
        // The file the program's store would make first, so that the document seems to be there.
        drop(claudia_document_file::JsonLinesStore::open(folder.file(), folder.session()).unwrap());
        Ok(FailingStore::after(0, Then::Panic))
    });
    let created = documents.create().await;
    assert!(matches!(created, Err(Error::DocumentHostEnded)), "{created:?}");
    documents.stop().await;
}

/// After a document host panicked as it created its document, the folder it left is refused, also to a window that
/// asks for it by its id in the same run (D3112, Taiga #1046).
#[tokio::test]
async fn a_document_left_by_a_panic_as_it_was_created_is_refused() {
    let scratch = Scratch::new("create-panics-then-attach");
    let data = DataFolder::lock(scratch.0.join("data")).unwrap();
    let documents = Documents::with_stores(data, |folder| {
        drop(claudia_document_file::JsonLinesStore::open(folder.file(), folder.session()).unwrap());
        Ok(FailingStore::after(0, Then::Panic))
    });
    assert!(documents.create().await.is_err());
    let [id] = documents.data().document_ids().unwrap().try_into().unwrap();
    let refused = documents.attach_window(&id).await.unwrap_err();
    assert!(refused.to_string().contains("was not finished"), "{refused}");
    documents.stop().await;
}

/// A document whose creating step could not be stored leaves no folder (D3112).
#[tokio::test]
async fn a_document_whose_creating_step_is_not_stored_leaves_no_folder() {
    let scratch = Scratch::new("create-step-fails");
    let data = DataFolder::lock(scratch.0.join("data")).unwrap();
    let documents = Documents::with_stores(data, |folder| {
        drop(claudia_document_file::JsonLinesStore::open(folder.file(), folder.session()).unwrap());
        Ok(FailingStore::after(0, Then::Fail))
    });
    let refused = documents.create().await.unwrap_err();
    assert!(matches!(refused, Error::Document(_)), "{refused}");
    let left: Vec<_> = std::fs::read_dir(scratch.0.join("data").join("documents"))
        .unwrap()
        .collect();
    assert!(left.is_empty(), "{left:?}");
    documents.stop().await;
}

/// A document whose create failed and whose folder could not be removed is refused at the next start (D3112).
#[cfg(unix)]
#[tokio::test]
async fn a_document_whose_failed_create_could_not_be_removed_is_refused_at_the_next_start() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("create-not-removed");
    let data = DataFolder::lock(scratch.0.join("data")).unwrap();
    let documents = Documents::with_stores(data, |folder| {
        drop(claudia_document_file::JsonLinesStore::open(folder.file(), folder.session()).unwrap());
        // A folder whose entries cannot be removed, so that the removal after the failure fails.
        let made = folder.file().parent().unwrap().to_owned();
        std::fs::set_permissions(made, std::fs::Permissions::from_mode(0o555)).unwrap();
        Ok(FailingStore::after(0, Then::Fail))
    });
    assert!(documents.create().await.is_err());
    documents.stop().await;
    let [id] = documents.data().document_ids().unwrap().try_into().unwrap();
    drop(documents);
    let folder = scratch.0.join("data").join("documents").join(&id);
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    let documents = Documents::new(DataFolder::lock(scratch.0.join("data")).unwrap());
    let refused = documents.attach_window(&id).await.unwrap_err();
    assert!(refused.to_string().contains("was not finished"), "{refused}");
    documents.stop().await;
}

//! Windows on one device attach to a document's document host and detach from it; what a step from another device
//! delivers reaches every window attached; the document host ends when the last window detaches (D3081, Taiga
//! #1043).

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod common;

use claudia_core::replication::{AllowAll, AuthorId, Key, OpeningId, Primitive, Primitives, Replica, Step};
use claudia_server::Error;
use claudia_server::documents::{ConnectionSender, Documents};
use claudia_server::host::{AttachedWindow, WINDOW_EVENTS, WindowEvent};
use claudia_server::program::DataFolder;
use common::Scratch;

/// The documents of a data folder of the test's own.
fn documents(scratch: &Scratch) -> Documents {
    Documents::new(DataFolder::lock(scratch.path()).unwrap())
}

fn typing(text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("text"),
        after: None,
        text: text.to_owned(),
    }])
}

/// Steps another device made: the creating step, then `more` steps after it.
fn steps_of_a_peer(more: usize) -> Vec<Step<Primitives>> {
    let mut peer = Replica::new(OpeningId::from_random(77));
    let author = AuthorId(7);
    let mut steps = vec![
        peer.create(author, 0, Primitives::default(), &AllowAll)
            .unwrap()
            .clone(),
    ];
    for _ in 0..more {
        steps.push(peer.make(author, 0, typing("a"), &AllowAll).unwrap().clone());
    }
    steps
}

fn delivered(step: &Step<Primitives>) -> WindowEvent {
    WindowEvent::Delivered { steps: vec![step.id] }
}

fn connection(documents: &Documents, id: &str) -> ConnectionSender {
    documents.connection(id).unwrap()
}

/// Waits until the document host of `connection` has ended.
async fn ended(connection: ConnectionSender) {
    connection.closed().await;
}

async fn next(window: &mut AttachedWindow) -> Option<WindowEvent> {
    window.next_event().await
}

/// Must not break: E18.2. The key risk of the document host: what one device's step changes must reach every window
/// open on the document, each once and in order.
#[tokio::test]
async fn must_not_break_a_step_received_reaches_every_window_on_the_document() {
    let scratch = Scratch::new("fan-out");
    let documents = documents(&scratch);
    let mut ana = documents.attach_window("letter").await.unwrap();
    let mut ben = documents.attach_window("letter").await.unwrap();
    let steps = steps_of_a_peer(1);
    let connection = connection(&documents, "letter");
    for step in &steps {
        assert!(connection.receive(step.clone()).await);
    }
    for window in [&mut ana, &mut ben] {
        assert_eq!(next(window).await, Some(delivered(&steps[0])));
        assert_eq!(next(window).await, Some(delivered(&steps[1])));
    }
}

#[tokio::test]
async fn a_window_that_attaches_later_is_told_what_is_there_and_sent_only_what_comes_after() {
    let scratch = Scratch::new("later");
    let documents = documents(&scratch);
    let mut ana = documents.attach_window("letter").await.unwrap();
    let steps = steps_of_a_peer(1);
    let connection = connection(&documents, "letter");
    connection.receive(steps[0].clone()).await;
    assert_eq!(next(&mut ana).await, Some(delivered(&steps[0])));
    let mut ben = documents.attach_window("letter").await.unwrap();
    assert!(ben.version_vector().contains(steps[0].id));
    connection.receive(steps[1].clone()).await;
    assert_eq!(next(&mut ben).await, Some(delivered(&steps[1])));
}

#[tokio::test]
async fn a_window_that_detaches_is_sent_nothing_more_and_the_others_go_on() {
    let scratch = Scratch::new("detach");
    let documents = documents(&scratch);
    let ana = documents.attach_window("letter").await.unwrap();
    let mut ben = documents.attach_window("letter").await.unwrap();
    assert_ne!(ana.id(), ben.id());
    drop(ana);
    let step = steps_of_a_peer(0).remove(0);
    assert!(connection(&documents, "letter").receive(step.clone()).await);
    assert_eq!(next(&mut ben).await, Some(delivered(&step)));
}

#[tokio::test]
async fn the_document_host_ends_cleanly_when_the_last_window_detaches() {
    let scratch = Scratch::new("last");
    let documents = documents(&scratch);
    let ana = documents.attach_window("letter").await.unwrap();
    let ben = documents.attach_window("letter").await.unwrap();
    let connection = connection(&documents, "letter");
    connection.receive(steps_of_a_peer(0).remove(0)).await;
    drop(ana);
    drop(ben);
    ended(connection.clone()).await;
    assert!(!connection.receive(steps_of_a_peer(0).remove(0)).await);
    let folder = documents.data().open_document("letter").unwrap();
    assert_eq!(folder.not_closed_cleanly(), []);
}

#[tokio::test]
async fn a_document_opened_again_after_its_last_window_left_has_what_was_stored() {
    let scratch = Scratch::new("again");
    let documents = documents(&scratch);
    let step = steps_of_a_peer(0).remove(0);
    for _ in 0..20 {
        let mut window = documents.attach_window("letter").await.unwrap();
        connection(&documents, "letter").receive(step.clone()).await;
        if !window.version_vector().contains(step.id) {
            assert_eq!(next(&mut window).await, Some(delivered(&step)));
        }
        drop(window);
    }
    // Every window above attached while a document host was ending or had ended: none found the file still open.
    let window = documents.attach_window("letter").await.unwrap();
    assert!(window.version_vector().contains(step.id));
}

#[tokio::test]
async fn a_window_that_falls_behind_is_detached_and_the_others_are_served() {
    let scratch = Scratch::new("behind");
    let documents = documents(&scratch);
    let mut slow = documents.attach_window("letter").await.unwrap();
    let mut quick = documents.attach_window("letter").await.unwrap();
    let steps = steps_of_a_peer(WINDOW_EVENTS);
    let connection = connection(&documents, "letter");
    for step in &steps {
        connection.receive(step.clone()).await;
        assert_eq!(next(&mut quick).await, Some(delivered(step)));
    }
    for step in &steps[..WINDOW_EVENTS] {
        assert_eq!(next(&mut slow).await, Some(delivered(step)));
    }
    assert_eq!(next(&mut slow).await, None);
}

#[tokio::test]
async fn documents_have_document_hosts_of_their_own() {
    let scratch = Scratch::new("two");
    let documents = documents(&scratch);
    let mut letter = documents.attach_window("letter").await.unwrap();
    let mut memo = documents.attach_window("memo").await.unwrap();
    let step = steps_of_a_peer(0).remove(0);
    connection(&documents, "memo").receive(step.clone()).await;
    assert_eq!(next(&mut memo).await, Some(delivered(&step)));
    connection(&documents, "letter").receive(step.clone()).await;
    assert_eq!(next(&mut letter).await, Some(delivered(&step)));
}

#[tokio::test]
async fn a_document_that_cannot_be_opened_is_said_to_the_window() {
    let scratch = Scratch::new("refused");
    let documents = documents(&scratch);
    let refused = documents.attach_window("../elsewhere").await;
    assert!(matches!(refused, Err(Error::NotADocumentId)), "{refused:?}");
    assert!(matches!(documents.run_id("../elsewhere"), Err(Error::NotADocumentId)));
}

#[tokio::test]
async fn a_document_without_a_document_host_has_no_connection() {
    let scratch = Scratch::new("none");
    assert!(documents(&scratch).connection("letter").is_none());
}

#[tokio::test]
async fn a_documents_run_id_stays_the_same_in_a_run_also_across_its_document_hosts() {
    let scratch = Scratch::new("run");
    let documents = documents(&scratch);
    let run = documents.run_id("letter").unwrap();
    drop(documents.attach_window("letter").await.unwrap());
    let window = documents.attach_window("letter").await.unwrap();
    assert_eq!(documents.run_id("letter").unwrap(), run);
    let memo = documents.run_id("memo").unwrap();
    assert_ne!(memo, run);
    assert_ne!(memo.to_bytes(), run.to_bytes());
    drop(window);
}

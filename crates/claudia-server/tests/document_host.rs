//! Windows on one device attach to a document's document host and detach from it; what a step from another device
//! delivers reaches every window attached; every document of the data folder has its document host from the start
//! to the stop of the program, which closes each cleanly (D3081, D3091, Taiga #1043).

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod common;
mod empty_document;
mod signed_in;

use claudia_core::replication::{AllowAll, Dot, Key, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica};
use claudia_core::storage::SealedStep;
use claudia_encrypt::PasswordCost;
use claudia_server::Error;
use claudia_server::documents::{ConnectionSender, Documents};
use claudia_server::host::{AttachedWindow, ShownTextOperation, WINDOW_EVENTS, WindowCharId, WindowEvent, WindowGone};
use claudia_server::program::{DataFolder, DocumentId};
use common::Scratch;

/// The document "letter": named by its creating step, its opening 77 (D3110).
const LETTER: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x4d),
    counter: 1,
});
/// The document "memo", which stays empty (D3110).
const MEMO: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0xe0),
    counter: 1,
});

/// The documents of a data folder of the test's own, which holds the documents LETTER and MEMO.
fn documents(scratch: &Scratch) -> Documents {
    empty_document::make(scratch.path(), LETTER);
    empty_document::make(scratch.path(), MEMO);
    Documents::new(DataFolder::lock(scratch.path()).unwrap()).with_password_cost(PasswordCost::cheap())
}

/// The steps of another device, sealed as they come over a connection: one, then `more` after it, each of which puts in one
/// "a" at the head of the first paragraph of the document `id` (D3073).
fn steps_in(id: DocumentId, more: usize) -> Vec<SealedStep> {
    let insert = |after, text: String| {
        Primitives(vec![Primitive::Insert {
            sequence: Key::of_document("body"),
            after,
            text,
        }])
    };
    let mut maker = Replica::new(id.creating_step().opening);
    // As `empty_document::make` makes it.
    let creating = maker.create(
        signed_in::founding_author(id),
        0,
        insert(None, PARAGRAPH_BREAK.to_string()),
        &AllowAll,
    );
    let mut peer = Replica::new(OpeningId::from_random(78));
    peer.receive(creating.unwrap().clone(), &AllowAll).unwrap();
    let mut step = || {
        let typing = insert(Some(id.creating_step()), "a".to_owned());
        SealedStep::seal(peer.make(signed_in::founding_author(id), 0, typing, &AllowAll).unwrap())
    };
    (0..=more).map(|_| step()).collect()
}

/// Such steps in LETTER.
fn steps_of_a_peer(more: usize) -> Vec<SealedStep> {
    steps_in(LETTER, more)
}

/// Whether `event` is the text event of `step`, put in by another device and caused by no request: it puts in the
/// "a" named by the step's id.
fn delivered(event: Option<WindowEvent>, step: &SealedStep) -> bool {
    let Some(WindowEvent::Text {
        cause: None,
        operations,
    }) = event
    else {
        return false;
    };
    operations.iter().any(|operation| match operation {
        ShownTextOperation::Insert { chunk, .. } => chunk.first == WindowCharId::Real(step.id) && chunk.text == "a",
        ShownTextOperation::ParagraphBreak { .. } | ShownTextOperation::Delete { .. } => false,
    })
}

fn connection(documents: &Documents, id: DocumentId) -> ConnectionSender {
    documents.connection(id).unwrap()
}

async fn next(window: &mut AttachedWindow) -> Option<WindowEvent> {
    window.next_event().await
}

/// Whether the next two events of `window` are `step`'s text, then its line in the history.
async fn delivered_and_listed(window: &mut AttachedWindow, step: &SealedStep) -> bool {
    let delivered = delivered(next(window).await, step);
    let Some(WindowEvent::StepsListed { cause: None, lines, .. }) = next(window).await else {
        return false;
    };
    delivered && matches!(lines.as_slice(), [line] if line.step == step.id)
}

/// Must not break: E18.2. The key risk of the document host: what one device's step changes must reach every window
/// open on the document, each once and in order.
#[tokio::test]
async fn must_not_break_a_step_received_reaches_every_window_on_the_document() {
    let scratch = Scratch::new("fan-out");
    let documents = documents(&scratch);
    let mut ana = signed_in::window(&documents, LETTER).await.unwrap();
    let mut ben = signed_in::window(&documents, LETTER).await.unwrap();
    let steps = steps_of_a_peer(1);
    let connection = connection(&documents, LETTER);
    for step in &steps {
        assert!(connection.receive(step.clone()).await);
    }
    for window in [&mut ana, &mut ben] {
        assert!(delivered_and_listed(window, &steps[0]).await);
        assert!(delivered_and_listed(window, &steps[1]).await);
    }
}

#[tokio::test]
async fn a_window_that_attaches_later_is_told_what_is_there_and_sent_only_what_comes_after() {
    let scratch = Scratch::new("later");
    let documents = documents(&scratch);
    let mut ana = signed_in::window(&documents, LETTER).await.unwrap();
    let steps = steps_of_a_peer(1);
    let connection = connection(&documents, LETTER);
    connection.receive(steps[0].clone()).await;
    assert!(delivered(next(&mut ana).await, &steps[0]));
    let mut ben = signed_in::window(&documents, LETTER).await.unwrap();
    assert!(ben.version_vector().contains(steps[0].id));
    connection.receive(steps[1].clone()).await;
    assert!(delivered(next(&mut ben).await, &steps[1]));
}

#[tokio::test]
async fn a_window_that_detaches_is_sent_nothing_more_and_the_others_go_on() {
    let scratch = Scratch::new("detach");
    let documents = documents(&scratch);
    let ana = signed_in::window(&documents, LETTER).await.unwrap();
    let mut ben = signed_in::window(&documents, LETTER).await.unwrap();
    assert_ne!(ana.id(), ben.id());
    drop(ana);
    let step = steps_of_a_peer(0).remove(0);
    assert!(connection(&documents, LETTER).receive(step.clone()).await);
    assert!(delivered(next(&mut ben).await, &step));
}

#[tokio::test]
async fn a_document_host_stays_open_when_its_last_window_leaves() {
    let scratch = Scratch::new("stays");
    let documents = documents(&scratch);
    drop(signed_in::window(&documents, LETTER).await.unwrap());
    // Asked after the detach on the same channel, so answered after it is served: the window had left.
    let mut window = signed_in::window(&documents, LETTER).await.unwrap();
    let connection = connection(&documents, LETTER);
    let closed = tokio::select! {
        biased;
        () = connection.closed() => true,
        () = std::future::ready(()) => false,
    };
    assert!(!closed);
    let step = steps_of_a_peer(0).remove(0);
    assert!(connection.receive(step.clone()).await);
    assert!(delivered(next(&mut window).await, &step));
}

/// Must not break: E18.2. The key risk of document hosts open from start to stop: when the program stops, every one
/// must close its store cleanly, or the next start recovers openings that crashed only in appearance.
#[tokio::test]
async fn must_not_break_every_document_host_closes_cleanly_when_the_program_stops() {
    let scratch = Scratch::new("stop");
    let documents = documents(&scratch);
    let mut letter = signed_in::window(&documents, LETTER).await.unwrap();
    let connection = connection(&documents, LETTER);
    drop(signed_in::window(&documents, MEMO).await.unwrap());
    documents.stop().await;
    connection.closed().await;
    assert_eq!(next(&mut letter).await, None);
    assert_eq!(letter.why_gone().await, WindowGone::Stopping);
    assert!(!connection.receive(steps_of_a_peer(0).remove(0)).await);
    for id in [LETTER, MEMO] {
        let folder = documents.data().open_document(id).unwrap();
        assert_eq!(folder.not_closed_cleanly(), [], "{id}");
    }
}

#[tokio::test]
async fn the_documents_of_the_working_folder_are_open_from_the_start_with_what_was_stored() {
    let scratch = Scratch::new("start");
    let step = steps_of_a_peer(0).remove(0);
    {
        let documents = documents(&scratch);
        let mut window = signed_in::window(&documents, LETTER).await.unwrap();
        connection(&documents, LETTER).receive(step.clone()).await;
        assert!(delivered(next(&mut window).await, &step));
        drop(signed_in::window(&documents, MEMO).await.unwrap());
        documents.stop().await;
    }
    let documents = documents(&scratch);
    documents.open_all().unwrap();
    assert_eq!(documents.data().document_ids().unwrap(), [LETTER, MEMO]);
    assert!(documents.connection(LETTER).is_some());
    assert!(documents.connection(MEMO).is_some());
    let window = signed_in::window(&documents, LETTER).await.unwrap();
    assert!(window.version_vector().contains(step.id));
}

#[tokio::test]
async fn a_window_on_an_id_with_no_document_is_refused_and_nothing_is_made() {
    let scratch = Scratch::new("unknown");
    let documents = documents(&scratch);
    let unknown = DocumentId::of_creating_step(Dot {
        opening: OpeningId::from_random(0x4e),
        counter: 1,
    });
    let refused = signed_in::window(&documents, unknown).await;
    assert!(matches!(refused, Err(Error::NoSuchDocument)), "{refused:?}");
    assert!(
        !scratch
            .path()
            .join("documents")
            .join("0000000000000000000000000000004e-1")
            .exists()
    );
    assert!(documents.connection(unknown).is_none());
}

#[tokio::test]
async fn a_data_folder_without_documents_opens_none() {
    let scratch = Scratch::new("empty");
    let documents = Documents::new(DataFolder::lock(scratch.path()).unwrap()).with_password_cost(PasswordCost::cheap());
    documents.open_all().unwrap();
    documents.stop().await;
}

#[tokio::test]
async fn a_window_that_falls_behind_is_detached_and_the_others_are_served() {
    let scratch = Scratch::new("behind");
    let documents = documents(&scratch);
    let mut slow = signed_in::window(&documents, LETTER).await.unwrap();
    let mut quick = signed_in::window(&documents, LETTER).await.unwrap();
    let steps = steps_of_a_peer(WINDOW_EVENTS / 2);
    let connection = connection(&documents, LETTER);
    for step in &steps {
        connection.receive(step.clone()).await;
        assert!(delivered_and_listed(&mut quick, step).await);
    }
    for step in &steps[..WINDOW_EVENTS / 2] {
        assert!(delivered_and_listed(&mut slow, step).await);
    }
    assert_eq!(next(&mut slow).await, None);
    assert_eq!(slow.why_gone().await, WindowGone::FellBehind);
}

#[tokio::test]
async fn documents_have_document_hosts_of_their_own() {
    let scratch = Scratch::new("two");
    let documents = documents(&scratch);
    let mut letter = signed_in::window(&documents, LETTER).await.unwrap();
    let mut memo = signed_in::window(&documents, MEMO).await.unwrap();
    let step = steps_in(MEMO, 0).remove(0);
    connection(&documents, MEMO).receive(step.clone()).await;
    assert!(delivered(next(&mut memo).await, &step));
    let step = steps_of_a_peer(0).remove(0);
    connection(&documents, LETTER).receive(step.clone()).await;
    assert!(delivered(next(&mut letter).await, &step));
}

#[tokio::test]
async fn a_document_without_a_document_host_has_no_connection() {
    let scratch = Scratch::new("none");
    assert!(documents(&scratch).connection(LETTER).is_none());
}

#[tokio::test]
async fn a_documents_program_run_id_stays_the_same_in_a_run_also_across_its_document_hosts() {
    let scratch = Scratch::new("program-run");
    let documents = documents(&scratch);
    let program_run = documents.program_run_id(LETTER).unwrap();
    drop(signed_in::window(&documents, LETTER).await.unwrap());
    let window = signed_in::window(&documents, LETTER).await.unwrap();
    assert_eq!(documents.program_run_id(LETTER).unwrap(), program_run);
    let memo = documents.program_run_id(MEMO).unwrap();
    assert_ne!(memo, program_run);
    assert_ne!(memo.to_bytes(), program_run.to_bytes());
    drop(window);
}

#[tokio::test]
async fn once_the_program_stops_no_document_is_opened_again() {
    let scratch = Scratch::new("stopped");
    let documents = documents(&scratch);
    drop(signed_in::window(&documents, LETTER).await.unwrap());
    documents.stop().await;
    let refused = signed_in::window(&documents, LETTER).await;
    assert!(matches!(refused, Err(Error::Stopping)), "{refused:?}");
    assert!(matches!(
        signed_in::window(&documents, MEMO).await,
        Err(Error::Stopping)
    ));
    documents.open_all().unwrap();
    assert!(documents.connection(LETTER).is_none());
}

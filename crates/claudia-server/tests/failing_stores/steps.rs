//! Steps from a connection that fail to be stored, unsealed or taken in, and a store that fails, which closes its
//! document.

use claudia_core::storage::SealedStep;
use claudia_server::Error;
use claudia_server::documents::Documents;
use claudia_server::host::WindowEvent;

use super::failing_store::{FailingStore, Then};
use super::{LETTER, MEMO, Scratch, data_with_documents, opened, received, steps_of_a_peer};

#[test]
fn only_what_was_stored_is_passed_on_when_a_receive_fails_part_way() {
    let scratch = Scratch::new("part-way");
    let mut host = opened(&scratch, FailingStore::after(2, Then::Fail));
    let window = host.attach().window;
    let steps = steps_of_a_peer(&["a", "b"]);
    // The last two wait for the creating step; its arrival delivers it and the next, then the store fails.
    assert_eq!(received(&mut host, &steps[2].clone()), []);
    assert_eq!(received(&mut host, &steps[1].clone()), []);
    let events = received(&mut host, &steps[0].clone());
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
    assert_eq!(received(&mut host, &damaged), []);
    assert!(!host.attach().version_vector.contains(creating.id));
    // The step itself, sealed as it was made, is taken in after.
    assert_ne!(received(&mut host, &creating), []);
}

#[test]
fn a_sealed_step_whose_bytes_are_another_steps_is_refused_and_passed_on_to_nobody() {
    let scratch = Scratch::new("other-id");
    let mut host = opened(&scratch, FailingStore::default());
    host.attach();
    let steps = steps_of_a_peer(&["a"]);
    received(&mut host, &steps[0]);
    // Named as the creating step, it holds the next one: a peer could pass it off as either.
    let passed_off = SealedStep {
        id: steps[0].id,
        bytes: steps[1].bytes.clone(),
    };
    assert_eq!(received(&mut host, &passed_off), []);
    assert!(!host.attach().version_vector.contains(steps[1].id));
}

#[test]
fn a_step_delivered_before_is_passed_on_to_nobody() {
    let scratch = Scratch::new("twice");
    let mut host = opened(&scratch, FailingStore::default());
    host.attach();
    let step = steps_of_a_peer(&[]).remove(0);
    received(&mut host, &step.clone());
    assert_eq!(received(&mut host, &step), []);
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

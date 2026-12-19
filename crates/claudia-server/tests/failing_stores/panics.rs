//! A panic in a document host stays in its document.

use claudia_server::documents::Documents;
use claudia_server::host::WindowEvent;

use super::failing_store::{FailingStore, Then};
use super::{LETTER, MEMO, Scratch, data_with_documents, steps_of_a_peer};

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

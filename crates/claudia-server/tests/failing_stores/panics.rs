//! A panic in a document host stays in its document.

use claudia_server::documents::Documents;
use claudia_server::host::WindowGone;

use super::failing_store::{FailingStore, Then};
use super::{
    LETTER, LONG, MEMO, Scratch, data_with_documents, lists_a_step, shows, steps_in, steps_of_a_peer, with_a_document,
};

/// Documents whose stores, in memory and new at every opening, panic at their second append.
fn panicking(scratch: &Scratch) -> Documents<FailingStore> {
    Documents::with_stores(data_with_documents(scratch), |folder| {
        Ok(with_a_document(folder, |store| store.fails_after(1, Then::Panic)))
    })
}

/// Must not break: E18.2. The key risk of one task per document: a panic in one document must close its windows and
/// leave every other document as it was, and the document must open again (coding standards §6).
#[tokio::test]
async fn must_not_break_a_panic_stays_in_its_document() {
    let scratch = Scratch::new("panic");
    let documents = panicking(&scratch);
    let mut letter = crate::signed_in::window(&documents, LETTER).await.unwrap();
    let mut memo = crate::signed_in::window(&documents, MEMO).await.unwrap();
    let steps = steps_of_a_peer(&["a", "b"]);
    let letter_connection = documents.connection(LETTER).unwrap();
    for step in &steps[1..] {
        letter_connection.receive(step.clone()).await;
    }
    assert!(shows(letter.next_event().await.as_ref(), "a"));
    assert!(lists_a_step(letter.next_event().await.as_ref()));
    assert_eq!(letter.next_event().await, None);
    assert_eq!(letter.why_gone().await, WindowGone::HostEnded);

    let step = steps_in(MEMO, &["m"]).remove(1);
    documents.connection(MEMO).unwrap().receive(step).await;
    assert!(shows(memo.next_event().await.as_ref(), "m"));

    let mut again = crate::signed_in::window(&documents, LETTER).await.unwrap();
    documents.connection(LETTER).unwrap().receive(steps[1].clone()).await;
    assert!(shows(again.next_event().await.as_ref(), "a"));
}

#[tokio::test]
async fn a_document_whose_host_panicked_is_still_in_the_list() {
    let scratch = Scratch::new("panic-list");
    let documents = panicking(&scratch);
    documents.open_all().unwrap();
    let mut letter = crate::signed_in::window(&documents, LETTER).await.unwrap();
    for step in &steps_of_a_peer(&["a", "b"])[1..] {
        documents.connection(LETTER).unwrap().receive(step.clone()).await;
    }
    while letter.next_event().await.is_some() {}
    assert_eq!(letter.why_gone().await, WindowGone::HostEnded);
    let mut listed: Vec<_> = documents.overviews(LONG).await;
    listed.sort_by_key(|&(id, _)| id);
    let ids: Vec<_> = listed
        .iter()
        .map(|&(id, ref overview)| (id, overview.is_some()))
        .collect();
    assert_eq!(ids, [(LETTER, true), (MEMO, true)]);
}

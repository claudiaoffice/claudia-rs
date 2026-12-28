//! Creating a document whose store fails or panics (D3112, Taiga #1046).

use claudia_encrypt::PasswordCost;
use claudia_server::Error;
use claudia_server::documents::Documents;
use claudia_server::program::{DataFolder, DocumentFolder};

use crate::new_document::new_document;

use super::Scratch;
use super::failing_store::{FailingStore, Then};

/// A document host that panics as it creates its document is not started again: the folder holds the store's first
/// line but no creating step, which an open would serve as a document (D3112, Taiga #1046).
#[tokio::test]
async fn a_document_host_that_panics_as_it_creates_is_not_started_again() {
    let scratch = Scratch::new("create-panics");
    let data = DataFolder::lock(scratch.0.join("data")).unwrap();
    let documents = Documents::with_stores(data, |_| Ok(FailingStore::after(0, Then::Panic)));
    let created = documents.create(new_document("Ana", "")).await;
    assert!(matches!(created, Err(Error::DocumentHostEnded)), "{created:?}");
    documents.stop().await;
}

/// After a document host panicked as it created its document, the folder it left is refused, also to a window that
/// asks for it by its id in the same run (D3112, Taiga #1046).
#[tokio::test]
async fn a_document_left_by_a_panic_as_it_was_created_is_refused() {
    let scratch = Scratch::new("create-panics-then-attach");
    let data = DataFolder::lock(scratch.0.join("data")).unwrap();
    let documents = Documents::with_stores(data, |_| Ok(FailingStore::after(0, Then::Panic)));
    assert!(documents.create(new_document("Ana", "")).await.is_err());
    let [id] = documents.data().document_ids().unwrap().try_into().unwrap();
    let refused = crate::signed_in::window(&documents, id).await.unwrap_err();
    assert!(refused.to_string().contains("was not finished"), "{refused}");
    documents.stop().await;
}

/// A document whose creating step, or whose people, could not be stored leaves no folder (D3112).
#[tokio::test]
async fn a_document_whose_creating_step_or_people_are_not_stored_leaves_no_folder() {
    let no_step = |_: &DocumentFolder| Ok(FailingStore::after(0, Then::Fail));
    let no_people = |_: &DocumentFolder| {
        let mut store = FailingStore::default();
        store.people_from = Some((0, Then::Fail));
        Ok(store)
    };
    leaves_no_folder("create-step-fails", no_step).await;
    leaves_no_folder("create-people-fail", no_people).await;
}

async fn leaves_no_folder(test: &str, open_store: fn(&DocumentFolder) -> Result<FailingStore, Error>) {
    let scratch = Scratch::new(test);
    let data = DataFolder::lock(scratch.0.join("data")).unwrap();
    let documents = Documents::with_stores(data, open_store).with_password_cost(PasswordCost::cheap());
    let refused = documents.create(new_document("Ana", "")).await.unwrap_err();
    assert!(matches!(refused, Error::Document(_)), "{refused}");
    let left: Vec<_> = std::fs::read_dir(scratch.0.join("data").join("documents"))
        .unwrap()
        .collect();
    assert!(left.is_empty(), "{left:?}");
    assert!(!scratch.0.join("data").join("Claudia").join("Untitled.claudia").exists());
    documents.stop().await;
}

/// A document whose create failed and whose file could not be removed is gone after the next start (D3224).
#[cfg(unix)]
#[tokio::test]
async fn a_document_whose_failed_create_could_not_be_removed_is_gone_after_the_next_start() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("create-not-removed");
    let working = scratch.0.join("data").join("Claudia");
    let data = DataFolder::lock(scratch.0.join("data")).unwrap();
    let documents = Documents::with_stores(data, |folder| {
        // A folder whose entries cannot be removed, so that the removal after the failure fails.
        let made = folder.file().parent().unwrap().to_owned();
        std::fs::set_permissions(made, std::fs::Permissions::from_mode(0o555)).unwrap();
        Ok(FailingStore::after(0, Then::Fail))
    });
    let names = new_document("Ana", "");
    assert!(documents.create(names).await.is_err());
    documents.stop().await;
    drop(documents);
    std::fs::set_permissions(&working, std::fs::Permissions::from_mode(0o755)).unwrap();
    let documents =
        Documents::new(DataFolder::lock(scratch.0.join("data")).unwrap()).with_password_cost(PasswordCost::cheap());
    documents.open_all().unwrap();
    assert_eq!(documents.data().document_ids().unwrap(), []);
    assert!(!working.join("Untitled.claudia").exists());
    let left: Vec<_> = std::fs::read_dir(scratch.0.join("data").join("documents"))
        .unwrap()
        .collect();
    assert!(left.is_empty(), "{left:?}");
    documents.stop().await;
}

//! Creating a document whose store fails or panics (D3112, Taiga #1046).

use claudia_server::Error;
use claudia_server::documents::Documents;
use claudia_server::program::DataFolder;

use super::Scratch;
use super::failing_store::{FailingStore, Then};

/// A document host that panics as it creates its document is not started again: the folder holds the store's first
/// line but no creating step, which an open would serve as a document (D3112, Taiga #1046).
#[tokio::test]
async fn a_document_host_that_panics_as_it_creates_is_not_started_again() {
    let scratch = Scratch::new("create-panics");
    let data = DataFolder::lock(scratch.0.join("data")).unwrap();
    let documents = Documents::with_stores(data, |_| Ok(FailingStore::after(0, Then::Panic)));
    let created = documents
        .create(claudia_server::host::NewDocumentNames::default())
        .await;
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
    assert!(
        documents
            .create(claudia_server::host::NewDocumentNames::default())
            .await
            .is_err()
    );
    let [id] = documents.data().document_ids().unwrap().try_into().unwrap();
    let refused = documents.attach_window(id).await.unwrap_err();
    assert!(refused.to_string().contains("was not finished"), "{refused}");
    documents.stop().await;
}

/// A document whose creating step could not be stored leaves no folder (D3112).
#[tokio::test]
async fn a_document_whose_creating_step_is_not_stored_leaves_no_folder() {
    let scratch = Scratch::new("create-step-fails");
    let data = DataFolder::lock(scratch.0.join("data")).unwrap();
    let documents = Documents::with_stores(data, |_| Ok(FailingStore::after(0, Then::Fail)));
    let refused = documents
        .create(claudia_server::host::NewDocumentNames::default())
        .await
        .unwrap_err();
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
    let names = claudia_server::host::NewDocumentNames::default();
    assert!(documents.create(names).await.is_err());
    documents.stop().await;
    drop(documents);
    std::fs::set_permissions(&working, std::fs::Permissions::from_mode(0o755)).unwrap();
    let documents = Documents::new(DataFolder::lock(scratch.0.join("data")).unwrap());
    documents.open_all().unwrap();
    assert_eq!(documents.data().document_ids().unwrap(), []);
    assert!(!working.join("Untitled.claudia").exists());
    let left: Vec<_> = std::fs::read_dir(scratch.0.join("data").join("documents"))
        .unwrap()
        .collect();
    assert!(left.is_empty(), "{left:?}");
    documents.stop().await;
}

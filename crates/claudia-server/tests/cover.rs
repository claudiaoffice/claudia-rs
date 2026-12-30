//! A document's cover (D3277): what everybody who finds its file, and the list of a device where it is locked, can read of it.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod common;
mod new_document;

use std::path::Path;
use std::time::Duration;

use claudia_core::people::DocumentApp;
use claudia_core::storage::{CoverLine, Store};
use claudia_document_file::{JsonLinesStore, cover_in, read};
use claudia_encrypt::{DeviceId, PasswordCost};
use claudia_server::documents::Documents;
use claudia_server::host::DocumentOverview;
use claudia_server::program::{DataFolder, DocumentId};
use common::Scratch;
use new_document::new_document;

/// Some moment in 2026.
const CREATED: u64 = 1_798_000_000;

fn documents(data: &Path) -> Documents {
    let documents = not_opened(data);
    documents.open_all().unwrap();
    documents
}

fn not_opened(data: &Path) -> Documents {
    let documents = Documents::new(DataFolder::lock(data).unwrap()).with_clock(|| CREATED);
    documents
        .with_password_cost(PasswordCost::cheap())
        .sealed_on(DeviceId([4; 32]))
}

/// "Thesis" as Ana created it in `data`, no program running on it.
async fn anas_thesis(data: &Path) -> DocumentId {
    let ana = documents(data);
    let id = ana.create(new_document("Ana", "Thesis")).await.unwrap().document();
    ana.stop().await;
    id
}

async fn listed(documents: &Documents) -> DocumentOverview {
    let mut all = documents.overviews(Duration::from_secs(5)).await;
    assert_eq!(all.len(), 1);
    all.remove(0).1.unwrap()
}

fn file(data: &Path) -> std::path::PathBuf {
    data.join("Claudia").join("Thesis.claudia")
}

/// `data`'s file with its cover changed, as anybody can who has it.
fn change_the_cover(data: &Path, change: impl FnOnce(&mut CoverLine)) {
    let mut store = JsonLinesStore::open(file(data), data.join("session")).unwrap();
    let mut cover = store.cover().unwrap().unwrap();
    change(&mut cover);
    store.set_cover(&cover).unwrap();
}

/// Must not break: E18.9. The key risk of the list: it needs the text to say what a locked document is called, or says nothing of it.
#[tokio::test]
async fn must_not_break_a_locked_document_is_listed_by_its_cover_alone() {
    let scratch = Scratch::new("cover-list");
    let id = anas_thesis(scratch.path()).await;
    let said = cover_in(&file(scratch.path())).unwrap();
    let cover = said.cover.unwrap();
    assert_eq!((said.document, said.steps), (id.creating_step(), 1));
    assert_eq!((cover.title.as_str(), cover.app), ("Thesis", DocumentApp::Composes));
    assert_eq!((cover.created, cover.changed), (Some(CREATED), Some(CREATED)));
    let ana = documents(scratch.path());
    let known = listed(&ana).await;
    assert_eq!(
        (known.name.as_deref(), known.changed, known.windows),
        (Some("Thesis"), CREATED, 0)
    );
    assert_eq!(ana.debug_fingerprint(id).await, None, "nobody is signed in");
    ana.stop().await;
}

/// The title is in the cover alone: whoever may read the text later gets it from the people records.
#[tokio::test]
async fn the_title_is_a_people_record_of_the_owners_and_no_part_of_the_text() {
    let scratch = Scratch::new("cover-record");
    let ana = documents(scratch.path());
    let window = ana.create(new_document("Ana", "Thesis")).await.unwrap();
    assert_eq!(window.welcome().document_name.as_deref(), Some("Thesis"));
    let main = ana.debug_fingerprint(window.document()).await.unwrap();
    assert!(!format!("{main:?}").contains("Thesis"));
    drop(window);
    ana.stop().await;
    let Ok(people) = read(&file(scratch.path())).unwrap().people();
    let has_the_title = |bytes: &[u8]| bytes.windows(6).any(|bytes| bytes == b"Thesis");
    assert_eq!(
        people
            .records
            .iter()
            .filter(|record| has_the_title(&record.bytes))
            .count(),
        1
    );
}

/// Must not break: E18.9. Anybody can write in the line of a file they found: once Ana signs in, it says again what she wrote there.
#[tokio::test]
async fn must_not_break_a_cover_somebody_changed_in_the_file_is_put_right_as_its_owner_signs_in() {
    let scratch = Scratch::new("cover-false");
    let id = anas_thesis(scratch.path()).await;
    change_the_cover(scratch.path(), |cover| {
        cover.title = "Pay here".to_owned();
        cover.created = None;
        cover.changed = Some(7);
    });
    let ana = documents(scratch.path());
    let known = listed(&ana).await;
    assert_eq!(
        (known.name.as_deref(), known.changed),
        (Some("Pay here"), 7),
        "it can't tell"
    );
    let window = ana.open_as(id, "Ana", "Thesis-2027").await.unwrap();
    assert_eq!(window.welcome().document_name.as_deref(), Some("Thesis"));
    assert_eq!(listed(&ana).await.name.as_deref(), Some("Thesis"));
    drop(window);
    ana.stop().await;
    let cover = cover_in(&file(scratch.path())).unwrap().cover;
    let cover = cover.unwrap();
    assert_eq!((cover.title.as_str(), cover.created), ("Thesis", Some(CREATED)));
}

/// A document that a newer claudia made for an app this one doesn't know is listed, and stays one of that app.
#[tokio::test]
async fn a_kind_of_document_this_version_doesn_t_know_is_listed() {
    let scratch = Scratch::new("cover-kind");
    anas_thesis(scratch.path()).await;
    change_the_cover(scratch.path(), |cover| cover.app = DocumentApp::Unknown(9));
    let ana = documents(scratch.path());
    assert_eq!(listed(&ana).await.app, DocumentApp::Unknown(9));
    ana.stop().await;
    let cover = cover_in(&file(scratch.path())).unwrap().cover;
    assert_eq!(cover.unwrap().app, DocumentApp::Unknown(9));
}

//! The data folder: one program at a time (D3084).

mod common;

use claudia_core::replication::{Dot, OpeningId};
use claudia_server::Error;
use claudia_server::program::{DataFolder, DocumentId};
use common::Scratch;

/// Must not break: E18.2. The key risk of the data folder: two programs on one folder would give out the same
/// numbers to different steps in a document's store.
#[test]
fn must_not_break_a_second_program_on_one_data_folder_is_refused() {
    let scratch = Scratch::new("data-locked");
    let first = DataFolder::lock(scratch.path()).unwrap();
    let error = DataFolder::lock(scratch.path()).unwrap_err();
    assert!(matches!(error, Error::Locked { .. }), "{error}");
    assert!(error.to_string().contains("another claudia program"), "{error}");
    drop(first);
    DataFolder::lock(scratch.path()).unwrap();
}

#[test]
fn a_new_data_folder_is_made_with_its_settings() {
    let scratch = Scratch::new("data-new");
    let data = DataFolder::lock(scratch.path().join("deeper")).unwrap();
    assert!(scratch.path().join("deeper").join("settings.toml").is_file());
    assert_eq!(data.settings().radius(), 5);
}

/// The document "ab": named by the first dot of opening 171 (D3110).
const AB: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0xab),
    counter: 1,
});

#[test]
fn a_document_has_a_folder_of_its_own() {
    let scratch = Scratch::new("data-document");
    let data = DataFolder::lock(scratch.path()).unwrap();
    let folder = data.open_document(AB).unwrap();
    assert_eq!(
        folder.file(),
        scratch
            .path()
            .join("documents")
            .join("00000000000000ab-1")
            .join("document.jsonl")
    );
}

/// A folder's name is parsed where the documents are listed, and nowhere further in: a folder whose name is no
/// document's id in its one form, capitals included (D3110, D3114), holds no document, whatever is in it.
#[test]
fn a_folder_not_named_by_a_document_id_in_its_one_form_is_passed_over() {
    let scratch = Scratch::new("data-bad-id");
    let data = DataFolder::lock(scratch.path()).unwrap();
    let documents = scratch.path().join("documents");
    for name in [
        "00000000000000ac-1",
        "00000000000000AB-1",
        "00000000000000ab-01",
        "00000000000000ab-0",
        "ab-1",
        "letter",
        "a.b",
        "a b",
        "ä",
    ] {
        std::fs::create_dir_all(documents.join(name)).unwrap();
        std::fs::write(documents.join(name).join("document.jsonl"), "").unwrap();
    }
    let ac = DocumentId::of_creating_step(Dot {
        opening: OpeningId::from_random(0xac),
        counter: 1,
    });
    assert_eq!(data.document_ids().unwrap(), [ac]);
    assert!(!data.has_document(AB));
}

#[test]
fn a_data_folder_that_cannot_be_made_is_refused() {
    let scratch = Scratch::new("data-unmade");
    std::fs::create_dir_all(scratch.path()).unwrap();
    let file = scratch.path().join("a-file");
    std::fs::write(&file, "").unwrap();
    let error = DataFolder::lock(file.join("data")).unwrap_err();
    assert!(matches!(error, Error::Io { .. }), "{error}");
}

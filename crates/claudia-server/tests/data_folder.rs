//! The data folder: one program at a time (D3084).

mod common;

use claudia_server::Error;
use claudia_server::program::DataFolder;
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

#[test]
fn a_document_has_a_folder_of_its_own() {
    let scratch = Scratch::new("data-document");
    let data = DataFolder::lock(scratch.path()).unwrap();
    let folder = data.open_document("00000000000000ab-1").unwrap();
    assert_eq!(
        folder.file(),
        scratch
            .path()
            .join("documents")
            .join("00000000000000ab-1")
            .join("document.jsonl")
    );
}

#[test]
fn a_document_id_that_could_name_another_folder_is_refused() {
    let scratch = Scratch::new("data-bad-id");
    let data = DataFolder::lock(scratch.path()).unwrap();
    for id in [
        "",
        "..",
        "a/b",
        "a\\b",
        "ä",
        "a.b",
        "a b",
        "letter",
        "00000000000000AB-1",
    ] {
        let error = data.open_document(id).unwrap_err();
        assert!(matches!(error, Error::NotADocumentId), "{id:?}: {error}");
    }
    data.open_document("00000000000000ab-1").unwrap();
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

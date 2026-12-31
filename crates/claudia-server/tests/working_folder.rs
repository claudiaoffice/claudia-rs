//! The working folder (Taiga #1209, D3220–D3224): each document is one claudia file in it, which a person can copy, back
//! up and pass on; the rest is this device's own, in the data folder.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod common;
mod new_document;
mod signed_in;

use claudia_encrypt::PasswordCost;
use std::path::{Path, PathBuf};

use claudia_core::replication::{Dot, OpeningId};
use claudia_document_file::JsonLinesStore;
use claudia_server::Error;
use claudia_server::documents::Documents;
use claudia_server::program::{DataFolder, DocumentFolder, DocumentId};
use common::Scratch;
use new_document::new_document;

/// The documents of the data folder at `data`, opened as the program opens them at its start.
fn started(data: &Path) -> Documents {
    let documents = Documents::new(DataFolder::lock(data).unwrap()).with_password_cost(PasswordCost::cheap());
    documents.open_all().unwrap();
    documents
}

/// What a person sees in the folder at `path`, in order: no hidden files.
fn seen_in(path: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(path)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    names
}

/// Must not break: E18.13. The key risk of the story: Ana finds exactly one file for her document, and it is still the
/// only one after she typed and closed it.
#[tokio::test]
async fn must_not_break_a_new_document_is_exactly_one_file_called_as_the_document() {
    let scratch = Scratch::new("one-file");
    let working = scratch.path().join("Claudia");
    let documents = started(scratch.path());
    let id = documents
        .create(new_document("Ana", "Thesis"))
        .await
        .unwrap()
        .document();
    assert_eq!(seen_in(&working), ["Thesis.claudia"]);
    documents.stop().await;
    assert_eq!(seen_in(&working), ["Thesis.claudia"]);
    drop(documents);
    let documents = started(scratch.path());
    assert_eq!(documents.data().document_ids().unwrap(), [id]);
    let window = signed_in::window(&documents, id).await.unwrap();
    assert_eq!(window.document(), id);
    drop(window);
    documents.stop().await;
    assert_eq!(seen_in(&working), ["Thesis.claudia"]);
}

#[tokio::test]
async fn a_name_that_is_taken_is_numbered_whatever_has_it_and_in_any_capitals() {
    let scratch = Scratch::new("one-file-taken");
    let working = scratch.path().join("Claudia");
    let documents = started(scratch.path());
    std::fs::write(working.join("thesis.CLAUDIA"), "Ana's own words").unwrap();
    std::fs::create_dir(working.join("Thesis 2.claudia")).unwrap();
    for name in ["Thesis", "Thesis", "", ""] {
        documents.create(new_document("Ana", name)).await.unwrap();
    }
    documents.stop().await;
    assert_eq!(
        seen_in(&working),
        [
            "Thesis 2.claudia",
            "Thesis 3.claudia",
            "Thesis 4.claudia",
            "Untitled 2.claudia",
            "Untitled.claudia",
            "thesis.CLAUDIA"
        ]
    );
    assert_eq!(
        std::fs::read(working.join("thesis.CLAUDIA")).unwrap(),
        b"Ana's own words"
    );
}

/// The settings file in `data` that names the working folder `folder`.
fn set_working_folder(data: &Path, folder: &Path) {
    std::fs::create_dir_all(data).unwrap();
    let text = format!("format = 1\nworking_folder = '{}'\n", folder.display());
    std::fs::write(data.join("settings.toml"), text).unwrap();
}

#[tokio::test]
async fn another_working_folder_shows_only_its_own_documents_and_moves_none() {
    let scratch = Scratch::new("one-file-elsewhere");
    let (data, texts) = (scratch.path().join("data"), scratch.path().join("My texts"));
    let documents = started(&data);
    let thesis = documents
        .create(new_document("Ana", "Thesis"))
        .await
        .unwrap()
        .document();
    documents.stop().await;
    drop(documents);

    set_working_folder(&data, &texts);
    let documents = started(&data);
    assert_eq!(documents.data().working_folder(), texts);
    assert_eq!(documents.data().document_ids().unwrap(), []);
    assert!(matches!(
        signed_in::window(&documents, thesis).await,
        Err(Error::NoSuchDocument)
    ));
    documents.create(new_document("Ana", "Letter")).await.unwrap();
    documents.stop().await;
    drop(documents);
    assert_eq!(seen_in(&texts), ["Letter.claudia"]);
    assert_eq!(seen_in(&data.join("Claudia")), ["Thesis.claudia"]);

    // Set back, the old folder's document opens as it was, its author the same.
    std::fs::remove_file(data.join("settings.toml")).unwrap();
    let documents = started(&data);
    assert_eq!(documents.data().document_ids().unwrap(), [thesis]);
    documents.stop().await;
}

#[test]
fn the_usual_working_folder_is_taken_only_where_the_settings_name_none() {
    let scratch = Scratch::new("usual-working-folder");
    let (data, usual) = (scratch.path().join("data"), scratch.path().join("usual"));
    let locked = DataFolder::lock_with(&data, Some(usual.clone())).unwrap();
    assert_eq!(locked.working_folder(), usual);
    drop(locked);
    let set = scratch.path().join("set");
    set_working_folder(&data, &set);
    let locked = DataFolder::lock_with(&data, Some(usual)).unwrap();
    assert_eq!(locked.working_folder(), set);
}

/// Must not break: E18.13. The key risk of a working folder a person can choose: two programs in one would damage each
/// other's files.
#[test]
fn must_not_break_a_second_program_on_one_working_folder_is_refused() {
    let scratch = Scratch::new("working-locked");
    let texts = scratch.path().join("texts");
    let (ana, second) = (scratch.path().join("ana"), scratch.path().join("second"));
    set_working_folder(&ana, &texts);
    set_working_folder(&second, &texts);
    let first = DataFolder::lock(&ana).unwrap();
    let error = DataFolder::lock(&second).unwrap_err();
    assert!(matches!(error, Error::WorkingFolderLocked { .. }), "{error}");
    drop(first);
    DataFolder::lock(&second).unwrap();
}

#[test]
fn a_working_folder_that_cannot_be_made_is_said() {
    let scratch = Scratch::new("working-unmade");
    std::fs::create_dir_all(scratch.path()).unwrap();
    std::fs::write(scratch.path().join("file"), "").unwrap();
    let data = scratch.path().join("data");
    set_working_folder(&data, &scratch.path().join("file").join("texts"));
    let error = DataFolder::lock(&data).unwrap_err();
    assert!(matches!(error, Error::Io { .. }), "{error}");
}

/// Makes a document called `name` in the data folder at `data`, in a program of its own: its id.
async fn made(data: &Path, name: &str) -> DocumentId {
    let documents = started(data);
    let id = documents.create(new_document("Ana", name)).await.unwrap().document();
    documents.stop().await;
    id
}

/// Only what is a document's file counts, by what is in it, not by its name; a folder inside is not looked into.
#[tokio::test]
async fn only_claudia_files_with_a_document_in_them_are_documents() {
    let scratch = Scratch::new("working-others");
    let id = made(scratch.path(), "Thesis").await;
    let working = scratch.path().join("Claudia");
    let thesis = working.join("Thesis.claudia");
    std::fs::rename(&thesis, working.join("Old.claudia")).unwrap();
    std::fs::create_dir(working.join("inside")).unwrap();
    std::fs::copy(working.join("Old.claudia"), working.join("inside").join("Deep.claudia")).unwrap();
    std::fs::copy(working.join("Old.claudia"), working.join("Thesis.txt")).unwrap();
    std::fs::write(working.join("Words.claudia"), "not a store\n").unwrap();
    JsonLinesStore::make(&working.join("Nothing.claudia"), id.creating_step()).unwrap();
    let before = seen_in(&working);
    let documents = started(scratch.path());
    assert_eq!(documents.data().document_ids().unwrap(), [id]);
    signed_in::window(&documents, id).await.unwrap();
    documents.stop().await;
    assert_eq!(seen_in(&working), before, "nothing of a person's is removed");
}

/// Of two files of one document, claudia goes on with the one it used, whatever the other is called (D3220).
#[tokio::test]
async fn of_two_files_of_one_document_the_one_last_worked_on_is_taken() {
    let scratch = Scratch::new("working-two");
    let id = made(scratch.path(), "Thesis").await;
    let working = scratch.path().join("Claudia");
    std::fs::copy(working.join("Thesis.claudia"), working.join("A copy.claudia")).unwrap();
    let data = DataFolder::lock(scratch.path()).unwrap();
    assert_eq!(data.document_ids().unwrap(), [id]);
    assert_eq!(data.open_document(id).unwrap().file(), working.join("Thesis.claudia"));
    // Renamed as claudia runs, it is still the one used (D3225).
    std::fs::rename(working.join("Thesis.claudia"), working.join("B copy.claudia")).unwrap();
    data.document_ids().unwrap();
    assert_eq!(data.open_document(id).unwrap().file(), working.join("B copy.claudia"));
    // Renamed as claudia does not run, neither is known as the one used: none is taken until the person has chosen (D3229).
    drop(data);
    std::fs::rename(working.join("B copy.claudia"), working.join("C copy.claudia")).unwrap();
    let data = DataFolder::lock(scratch.path()).unwrap();
    assert_eq!(data.document_ids().unwrap(), []);
    assert!(matches!(
        data.open_document(id),
        Err(claudia_server::Error::NoSuchDocument)
    ));
    // Alone, it needs no choice.
    drop(data);
    std::fs::remove_file(working.join("C copy.claudia")).unwrap();
    let data = DataFolder::lock(scratch.path()).unwrap();
    assert_eq!(data.open_document(id).unwrap().file(), working.join("A copy.claudia"));
}

/// The document whose create a crash cut short, in these tests.
const HALF: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x4a1f),
    counter: 1,
});

/// How far a crash let a create or a fetch come (D3224).
enum Crashed {
    /// The document's folder names a file that was not made.
    BeforeItsFile,
    /// Its file is made, cut short in its first line, and it was never opened.
    InItsFile,
    /// It was opened, under the opening that was to create it.
    AsItWasCreated,
    /// It was opened, under an opening of this device's, to take in what another device sends.
    AsItWasFetched,
}

/// Leaves in the data folder `data` what such a crash leaves of [`HALF`]: its folder, and its file.
fn crash(data: &Path, how: &Crashed) -> (PathBuf, PathBuf) {
    let folder = data.join("documents").join(HALF.to_string());
    let file = data.join("Claudia").join("Half.claudia");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(folder.join("file.toml"), "format = 1\nname = \"Half.claudia\"\n").unwrap();
    let openings = |opening: &str| {
        let text = format!("format = 1\n[[openings]]\nid = \"{opening}\"\nstate = \"running\"\n");
        std::fs::write(folder.join("openings.toml"), text).unwrap();
    };
    match how {
        Crashed::BeforeItsFile => {}
        Crashed::InItsFile => std::fs::write(&file, "{\"claudia\":4,").unwrap(),
        Crashed::AsItWasCreated => {
            JsonLinesStore::make(&file, HALF.creating_step()).unwrap();
            openings("00000000000000000000000000004a1f");
        }
        Crashed::AsItWasFetched => {
            JsonLinesStore::make(&file, HALF.creating_step()).unwrap();
            openings("000000000000000000000000000000bb");
        }
    }
    (folder, file)
}

#[tokio::test]
async fn what_a_create_that_did_not_finish_left_is_gone_at_the_next_start() {
    for (name, how) in [
        ("named", Crashed::BeforeItsFile),
        ("made", Crashed::InItsFile),
        ("opened", Crashed::AsItWasCreated),
    ] {
        let scratch = Scratch::new(&format!("sweep-{name}"));
        let (folder, file) = crash(scratch.path(), &how);
        let documents = started(scratch.path());
        assert!(!file.exists(), "{name}: its file");
        assert!(!folder.exists(), "{name}: its folder");
        assert_eq!(documents.data().document_ids().unwrap(), []);
        documents.stop().await;
    }
}

/// A fetch that a crash cut short leaves a file with nothing in it too, which goes; what this device had of the document
/// from before stays.
#[tokio::test]
async fn what_a_fetch_that_did_not_finish_left_is_only_its_file() {
    let scratch = Scratch::new("sweep-fetched");
    let (folder, file) = crash(scratch.path(), &Crashed::AsItWasFetched);
    started(scratch.path()).stop().await;
    assert!(!file.exists());
    assert!(folder.exists());
}

/// Must not break: E18.13. The key risk of cleaning up: a document whose file is elsewhere for now, or whose creating
/// opening crashed long after, must lose nothing.
#[tokio::test]
async fn must_not_break_a_document_whose_file_was_moved_away_loses_nothing() {
    let scratch = Scratch::new("sweep-moved");
    let id = made(scratch.path(), "Thesis").await;
    let folder = scratch.path().join("documents").join(id.to_string());
    let creating = id.to_string();
    let (creating, _) = creating.split_once('-').unwrap();
    // As after a crash in the opening that created it, once it had its creating step.
    let openings = format!("format = 1\n[[openings]]\nid = \"{creating}\"\nstate = \"running\"\n");
    std::fs::write(folder.join("openings.toml"), openings).unwrap();
    let file = scratch.path().join("Claudia").join("Thesis.claudia");
    let away = scratch.path().join("Thesis.claudia");
    std::fs::rename(&file, &away).unwrap();
    let replica = std::fs::read(folder.join("replica.toml")).unwrap();
    let documents = started(scratch.path());
    assert_eq!(documents.data().document_ids().unwrap(), []);
    documents.stop().await;
    drop(documents);
    assert_eq!(std::fs::read(folder.join("replica.toml")).unwrap(), replica);
    std::fs::rename(&away, &file).unwrap();
    let documents = started(scratch.path());
    signed_in::window(&documents, id).await.unwrap();
    documents.stop().await;
}

/// The name of a file moved away is free again: a create under it that did not finish is not taken for the moved
/// document's.
#[tokio::test]
async fn must_not_break_a_create_that_did_not_finish_under_the_name_of_a_moved_file_costs_that_document_nothing() {
    let scratch = Scratch::new("sweep-same-name");
    let (moved, file) = crash(scratch.path(), &Crashed::AsItWasCreated);
    std::fs::write(moved.join("session"), "typed and not finished").unwrap();
    let (replica, half) = (
        "format = 1\nreplica = \"0000000000000007\"\n",
        "000000000000000000000000000000cc",
    );
    std::fs::write(moved.join("replica.toml"), replica).unwrap();
    // Its own file is elsewhere; this one is the second document's.
    let second = scratch.path().join("documents").join(format!("{half}-1"));
    std::fs::create_dir_all(&second).unwrap();
    std::fs::copy(moved.join("file.toml"), second.join("file.toml")).unwrap();
    std::fs::write(
        second.join("openings.toml"),
        format!("format = 1\n[[openings]]\nid = \"{half}\"\nstate = \"running\"\n"),
    )
    .unwrap();
    started(scratch.path()).stop().await;
    assert!(!file.exists());
    assert!(moved.join("session").exists() && moved.join("replica.toml").exists());
}

/// Unfinished typing is never cleaned up, whatever else says that the document's create did not finish.
#[tokio::test]
async fn must_not_break_a_folder_with_unfinished_typing_is_never_removed() {
    let scratch = Scratch::new("sweep-session");
    let (folder, _) = crash(scratch.path(), &Crashed::AsItWasCreated);
    std::fs::write(folder.join("session"), "typed and not finished").unwrap();
    started(scratch.path()).stop().await;
    assert!(folder.join("session").exists());
}

/// A file with nothing in it at all, under the name of a document that was here, is a person's copy that just begins.
#[tokio::test]
async fn must_not_break_a_file_being_put_back_as_claudia_starts_is_not_removed() {
    let scratch = Scratch::new("sweep-put-back");
    made(scratch.path(), "Thesis").await;
    let file = scratch.path().join("Claudia").join("Thesis.claudia");
    std::fs::write(&file, "").unwrap();
    started(scratch.path()).stop().await;
    assert!(file.exists());
}

/// A file of a newer claudia is refused and left as it is (coding standards §4).
#[tokio::test]
async fn a_newer_file_of_the_file_name_is_left_as_it_is() {
    let scratch = Scratch::new("working-newer-name");
    let id = made(scratch.path(), "Thesis").await;
    let kept = scratch.path().join("documents").join(id.to_string()).join("file.toml");
    let newer = "format = 2\nnames = [\"Thesis.claudia\"]\n";
    std::fs::write(&kept, newer).unwrap();
    let data = DataFolder::lock(scratch.path()).unwrap();
    let refused = data.open_document(id).unwrap_err();
    assert!(matches!(refused, Error::NewerFormat { .. }), "{refused}");
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), newer);
}

/// What claudia keeps for this device stays out of the file, and out of the folder a person copies.
#[test]
fn what_belongs_to_this_device_is_in_the_data_folder() {
    let scratch = Scratch::new("working-apart");
    let folder = DocumentFolder::open(scratch.path().join("device"), scratch.path().join("Letter.claudia")).unwrap();
    assert_eq!(folder.file(), scratch.path().join("Letter.claudia"));
    assert_eq!(folder.session(), scratch.path().join("device").join("session"));
}

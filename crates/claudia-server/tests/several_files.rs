//! A document with several files in the working folder (Taiga #1212, D3229): claudia works on the one in use, or on none
//! until the person has chosen; the others go to the folder "Set aside".

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod common;
mod new_document;
mod signed_in;

use claudia_encrypt::PasswordCost;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use claudia_document_file::JsonLinesStore;
use claudia_server::Error;
use claudia_server::documents::{ChoiceRefusal, Documents, FetchEnded};
use claudia_server::host::{AttachedWindow, RequestToken, TextEdit, WallClock, WindowGone};
use claudia_server::program::{DataFolder, DocumentId};
use common::Scratch;
use new_document::new_document;

/// Longer than a file must stay the same before it counts, and be out of sight before it is gone (D3225). The tests stop the
/// runtime's clock and move it on by this, so that nothing waits.
const SETTLED: Duration = Duration::from_millis(1100);

fn started(data: &Path) -> Documents {
    let documents = Documents::new(DataFolder::lock(data).unwrap()).with_password_cost(PasswordCost::cheap());
    documents.open_all().unwrap();
    documents
}

async fn looked(documents: &Documents) {
    documents.look_again().await.unwrap();
    tokio::time::advance(SETTLED).await;
    documents.look_again().await.unwrap();
}

/// The file called `name` in the working folder of `data`.
fn file(data: &Path, name: &str) -> PathBuf {
    data.join("Claudia").join(name)
}

/// The names in `folder`, but for hidden ones, in order.
fn names(folder: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<_> = names.filter(|name| !name.starts_with('.')).collect();
    names.sort();
    names
}

async fn type_at_the_head(window: &AttachedWindow, text: &str) {
    let edit = TextEdit {
        after: None,
        remove: None,
        text: text.to_owned(),
    };
    window.replace_text(RequestToken("1".to_owned()), edit).await.unwrap();
}

async fn text_of(documents: &Documents, id: DocumentId) -> String {
    let window = signed_in::window(documents, id).await.unwrap();
    let text = window.shown_text().await.unwrap();
    let chunks = text.paragraphs.iter().flat_map(|paragraph| &paragraph.chunks);
    chunks.map(|chunk| chunk.text.as_str()).collect()
}

/// Ana's "Thesis" in `data`, closed: "Thesis.claudia" reads "new old", and "Thesis copy.claudia", made before, "old".
async fn thesis_and_an_older_copy(data: &Path) -> DocumentId {
    let ana = started(data);
    let window = ana.create(new_document("Ana", "Thesis")).await.unwrap();
    let id = window.document();
    type_at_the_head(&window, "old").await;
    drop(window);
    ana.stop().await;
    drop(ana);
    let copy = data.join("copy");
    std::fs::copy(file(data, "Thesis.claudia"), &copy).unwrap();
    // A minute later, so that it is the one changed last.
    let ana = Documents::new(DataFolder::lock(data).unwrap())
        .with_password_cost(PasswordCost::cheap())
        .with_wall_clock(WallClock::set_off(60));
    ana.open_all().unwrap();
    let window = signed_in::window(&ana, id).await.unwrap();
    type_at_the_head(&window, "new ").await;
    drop(window);
    ana.stop().await;
    std::fs::rename(copy, file(data, "Thesis copy.claudia")).unwrap();
    id
}

/// The names of the document's files as the person is told of them, and which is in use.
async fn told(documents: &Documents, id: DocumentId) -> Vec<(String, bool)> {
    let files = documents.files_of(id).await.unwrap();
    files.into_iter().map(|file| (file.name, file.in_use)).collect()
}

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

/// Must not break: E18.13. The key risk of setting files aside: every word in them is still there, and the file gone on with
/// is the one chosen.
#[tokio::test(start_paused = true)]
async fn must_not_break_ana_goes_on_with_the_file_in_use_and_the_copy_is_set_aside_unchanged() {
    let scratch = Scratch::new("several-in-use");
    let data = scratch.path();
    let id = thesis_and_an_older_copy(data).await;
    let copy = std::fs::read(file(data, "Thesis copy.claudia")).unwrap();
    let ana = started(data);
    assert_eq!(
        told(&ana, id).await,
        [
            ("Thesis.claudia".to_owned(), true),
            ("Thesis copy.claudia".to_owned(), false)
        ]
    );
    ana.go_on_with(id, "Thesis.claudia", owned(&["Thesis copy.claudia", "Thesis.claudia"]))
        .await
        .unwrap();
    assert_eq!(names(&data.join("Claudia")), ["Set aside", "Thesis.claudia"]);
    let aside = file(data, "Set aside");
    assert_eq!(std::fs::read(aside.join("Thesis copy.claudia")).unwrap(), copy);
    assert_eq!(text_of(&ana, id).await, "new old");
    assert_eq!(told(&ana, id).await, [("Thesis.claudia".to_owned(), true)]);
    ana.stop().await;
}

/// The other file can be chosen too, but not while a window shows the one in use; both are what they were.
#[tokio::test(start_paused = true)]
async fn ana_changes_to_the_other_file_once_no_window_shows_the_one_in_use() {
    let scratch = Scratch::new("several-change");
    let data = scratch.path();
    let id = thesis_and_an_older_copy(data).await;
    let ana = started(data);
    let window = signed_in::window(&ana, id).await.unwrap();
    let change = || ana.go_on_with(id, "Thesis copy.claudia", owned(&["Thesis.claudia"]));
    assert_eq!(change().await, Err(ChoiceRefusal::OpenInAWindow));
    assert_eq!(names(&data.join("Claudia")), ["Thesis copy.claudia", "Thesis.claudia"]);
    drop(window);
    tokio::time::sleep(Duration::from_millis(100)).await;
    change().await.unwrap();
    assert_eq!(names(&data.join("Claudia")), ["Set aside", "Thesis copy.claudia"]);
    assert_eq!(text_of(&ana, id).await, "old");
    looked(&ana).await;
    assert_eq!(text_of(&ana, id).await, "old", "also after a look at the folder");
    ana.stop().await;
    drop(ana);
    let again = started(data);
    assert_eq!(text_of(&again, id).await, "old", "and after a restart");
    again.stop().await;
}

/// Must not break: E18.13. With several files and none in use, claudia works on none: it opens none, fetches none from
/// another device and writes nothing, until the person has chosen.
#[tokio::test(start_paused = true)]
async fn must_not_break_of_ten_files_none_is_worked_on_until_ben_has_chosen() {
    let scratch = Scratch::new("several-ten");
    let anas = scratch.path().join("ana");
    let id = thesis_and_an_older_copy(&anas).await;
    let data = scratch.path().join("ben");
    std::fs::create_dir_all(data.join("Claudia")).unwrap();
    for number in 1..10 {
        let to = file(&data, &format!("Copy {number}.claudia"));
        std::fs::copy(file(&anas, "Thesis copy.claudia"), to).unwrap();
    }
    std::fs::copy(file(&anas, "Thesis.claudia"), file(&data, "Newest.claudia")).unwrap();
    let before = std::fs::read(file(&data, "Newest.claudia")).unwrap();

    let ben = Documents::new(DataFolder::lock(&data).unwrap()).with_password_cost(PasswordCost::cheap());
    ben.open_all().unwrap();
    looked(&ben).await;
    let refused = signed_in::window(&ben, id).await;
    assert!(matches!(refused, Err(Error::SeveralFiles)), "{refused:?}");
    assert_eq!(ben.fetch(id).await, FetchEnded::Here);
    assert!(matches!(ben.connect(id), Err(Error::SeveralFiles)));
    assert_eq!(names(&data.join("Claudia")).len(), 10, "none was fetched beside them");
    assert_eq!(names(&data.join("documents")), [""; 0], "nothing is kept of it");
    let listed = ben.overviews(Duration::from_secs(5)).await;
    let listed: Vec<_> = listed
        .iter()
        .map(|(id, known)| (*id, known.as_ref().unwrap().name.as_deref()))
        .collect();
    assert_eq!(listed, [(id, Some("Thesis"))], "listed once");

    // Nothing is still being copied, so nothing is waited for.
    let files = tokio::time::timeout(Duration::from_secs(5), told(&ben, id))
        .await
        .unwrap();
    assert_eq!(files.len(), 10);
    assert_eq!(
        files[0],
        ("Newest.claudia".to_owned(), false),
        "the one changed last first"
    );
    assert!(files.iter().all(|(_, in_use)| !in_use));
    assert_eq!(std::fs::read(file(&data, "Newest.claudia")).unwrap(), before);

    let others = files[1..].iter().map(|(name, _)| name.clone()).collect();
    ben.go_on_with(id, "Newest.claudia", others).await.unwrap();
    assert_eq!(text_of(&ben, id).await, "new old");
    assert_eq!(names(&data.join("Claudia")), ["Newest.claudia", "Set aside"]);
    assert_eq!(names(&file(&data, "Set aside")).len(), 9);
    ben.stop().await;
}

/// Files put into the folder while claudia runs, one after the other: the first to arrive is not taken for the one chosen,
/// and a file the person was not told of is not moved.
#[tokio::test(start_paused = true)]
async fn files_that_come_while_claudia_runs_are_asked_about_and_one_not_told_of_stays() {
    let scratch = Scratch::new("several-come");
    let anas = scratch.path().join("ana");
    let id = thesis_and_an_older_copy(&anas).await;
    let data = scratch.path().join("ben");
    let ben = started(&data);
    std::fs::copy(file(&anas, "Thesis.claudia"), file(&data, "One.claudia")).unwrap();
    ben.look_again().await.unwrap();
    tokio::time::advance(SETTLED).await;
    std::fs::copy(file(&anas, "Thesis.claudia"), file(&data, "Two.claudia")).unwrap();
    let mut files = told(&ben, id).await;
    files.sort();
    let none_in_use = |names: &[&str]| -> Vec<_> { names.iter().map(|&name| (name.to_owned(), false)).collect() };
    assert_eq!(
        files,
        none_in_use(&["One.claudia", "Two.claudia"]),
        "waited for the second"
    );
    std::fs::copy(file(&anas, "Thesis.claudia"), file(&data, "Three.claudia")).unwrap();
    ben.go_on_with(
        id,
        "One.claudia",
        owned(&["Two.claudia", "../../ana/Claudia/Thesis.claudia"]),
    )
    .await
    .unwrap();
    assert_eq!(
        names(&data.join("Claudia")),
        ["One.claudia", "Set aside", "Three.claudia"]
    );
    assert!(
        file(&anas, "Thesis.claudia").exists(),
        "a name that leads elsewhere moves nothing"
    );
    let gone = ben.go_on_with(id, "Two.claudia", Vec::new()).await;
    assert_eq!(gone, Err(ChoiceRefusal::Changed));
    ben.stop().await;
}

/// Must not break: E18.13. A file set aside is never written over another one there.
#[tokio::test(start_paused = true)]
async fn must_not_break_a_name_taken_in_set_aside_is_numbered() {
    let scratch = Scratch::new("several-taken");
    let data = scratch.path();
    let id = thesis_and_an_older_copy(data).await;
    let aside = file(data, "Set aside");
    std::fs::create_dir(&aside).unwrap();
    std::fs::write(aside.join("THESIS COPY.claudia"), "from last week").unwrap();
    let ana = started(data);
    ana.go_on_with(id, "Thesis.claudia", owned(&["Thesis copy.claudia"]))
        .await
        .unwrap();
    assert_eq!(names(&aside), ["THESIS COPY.claudia", "Thesis copy 2.claudia"]);
    assert_eq!(
        std::fs::read(aside.join("THESIS COPY.claudia")).unwrap(),
        b"from last week"
    );
    ana.stop().await;
}

/// A file that cannot be moved is said, and stays: here something else is called as the folder is.
#[tokio::test(start_paused = true)]
async fn a_file_that_cannot_be_set_aside_stays_where_it_is() {
    let scratch = Scratch::new("several-not-moved");
    let data = scratch.path();
    let id = thesis_and_an_older_copy(data).await;
    std::fs::write(file(data, "Set aside"), "a file").unwrap();
    let ana = started(data);
    let refused = ana
        .go_on_with(id, "Thesis.claudia", owned(&["Thesis copy.claudia"]))
        .await;
    assert_eq!(refused, Err(ChoiceRefusal::CannotBeSetAside));
    assert!(file(data, "Thesis copy.claudia").exists());
    assert_eq!(text_of(&ana, id).await, "new old");
    ana.stop().await;
}

/// Must not break: E18.13. A file that cannot be opened moves none, and claudia goes on with the one it used: whether that shows
/// as it is read, or only as its document host opens it.
#[tokio::test(start_paused = true)]
async fn must_not_break_a_chosen_file_that_does_not_open_changes_nothing() {
    let scratch = Scratch::new("several-damaged");
    let data = scratch.path();
    let id = thesis_and_an_older_copy(data).await;
    let both = ["Thesis copy.claudia", "Thesis.claudia"];
    let fails_late = Documents::with_stores(DataFolder::lock(data).unwrap(), |folder| {
        if folder.file().ends_with("Thesis copy.claudia") {
            return Err(Error::OtherDocument);
        }
        JsonLinesStore::open(folder.file(), folder.session()).map_err(|error| Error::Document(Box::new(error)))
    });
    fails_late.open_all().unwrap();
    let refused = fails_late.go_on_with(id, both[0], owned(&[both[1]])).await;
    assert_eq!(refused, Err(ChoiceRefusal::CannotBeOpened));
    assert_eq!(names(&data.join("Claudia")), both);
    let files = fails_late.files_of(id).await.unwrap();
    assert!(files[0].in_use && files[0].name == both[1]);
    assert!(signed_in::window(&fails_late, id).await.is_ok());
    fails_late.stop().await;
    drop(fails_late);

    let ana = started(data);
    assert!(ana.files_of(id).await.unwrap()[1].changed.is_some());
    let mut damaged = std::fs::read(file(data, both[0])).unwrap();
    damaged.extend_from_slice(b"damaged\nmore\n");
    std::fs::write(file(data, both[0]), damaged).unwrap();
    looked(&ana).await;
    let files = ana.files_of(id).await.unwrap();
    assert_eq!((files[1].name.as_str(), files[1].changed), (both[0], None));
    let refused = ana.go_on_with(id, both[0], owned(&[both[1]])).await;
    assert_eq!(refused, Err(ChoiceRefusal::CannotBeOpened));
    assert_eq!(names(&data.join("Claudia")), both);
    assert_eq!(text_of(&ana, id).await, "new old");
    ana.stop().await;
}

/// The file in use is deleted, and two copies stay: neither is taken unasked, and the window is told that its file is gone.
#[tokio::test(start_paused = true)]
async fn when_the_file_in_use_goes_and_two_copies_stay_neither_is_taken_unasked() {
    let scratch = Scratch::new("several-gone");
    let data = scratch.path();
    let id = thesis_and_an_older_copy(data).await;
    std::fs::copy(file(data, "Thesis copy.claudia"), file(data, "Another.claudia")).unwrap();
    let ana = started(data);
    let mut window = signed_in::window(&ana, id).await.unwrap();
    std::fs::remove_file(file(data, "Thesis.claudia")).unwrap();
    looked(&ana).await;
    let ended = async { while window.next_event().await.is_some() {} };
    tokio::time::timeout(Duration::from_secs(5), ended).await.unwrap();
    assert_eq!(window.why_gone().await, WindowGone::FileGone);
    assert!(matches!(signed_in::window(&ana, id).await, Err(Error::SeveralFiles)));
    // One taken away by hand leaves one, which opens without a question.
    std::fs::remove_file(file(data, "Another.claudia")).unwrap();
    looked(&ana).await;
    assert_eq!(told(&ana, id).await, [("Thesis copy.claudia".to_owned(), true)]);
    assert_eq!(text_of(&ana, id).await, "old");
    ana.stop().await;
}

/// A first replica that waits for another device ends when several files of its document are put into the folder: the person
/// chooses among them.
#[tokio::test(start_paused = true)]
async fn a_first_replica_that_waits_ends_when_several_files_come() {
    let scratch = Scratch::new("several-first-replica");
    let anas = scratch.path().join("ana");
    let id = thesis_and_an_older_copy(&anas).await;
    let data = scratch.path().join("ben");
    let ben = Documents::new(DataFolder::lock(&data).unwrap()).with_password_cost(PasswordCost::cheap());
    let ben = Arc::new(ben);
    let fetching = tokio::spawn({
        let ben = Arc::clone(&ben);
        async move { ben.fetch(id).await }
    });
    while ben.here().is_empty() {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    for name in ["One.claudia", "Two.claudia"] {
        std::fs::copy(file(&anas, "Thesis.claudia"), file(&data, name)).unwrap();
    }
    looked(&ben).await;
    assert!(ben.connection(id).is_none());
    assert_eq!(fetching.await.unwrap(), FetchEnded::LookAgain);
    ben.go_on_with(id, "One.claudia", owned(&["Two.claudia"]))
        .await
        .unwrap();
    assert_eq!(text_of(&ben, id).await, "new old");
    ben.stop().await;
}

/// Must not break: E18.13. When the file in use is damaged, its good copy can still be reached: the document stays listed.
#[tokio::test(start_paused = true)]
async fn must_not_break_a_damaged_file_in_use_does_not_hide_its_good_copy() {
    let scratch = Scratch::new("several-used-damaged");
    let data = scratch.path();
    let id = thesis_and_an_older_copy(data).await;
    let mut damaged = std::fs::read(file(data, "Thesis.claudia")).unwrap();
    damaged.extend_from_slice(b"damaged\nmore\n");
    std::fs::write(file(data, "Thesis.claudia"), damaged).unwrap();
    let ana = started(data);
    assert!(signed_in::window(&ana, id).await.is_err());
    let listed = ana.overviews(Duration::from_secs(5)).await;
    let listed: Vec<_> = listed
        .iter()
        .map(|(id, known)| (*id, known.as_ref().unwrap().name.as_deref()))
        .collect();
    assert_eq!(listed, [(id, Some("Thesis"))]);
    ana.go_on_with(id, "Thesis copy.claudia", owned(&["Thesis.claudia"]))
        .await
        .unwrap();
    assert_eq!(text_of(&ana, id).await, "old");
    ana.stop().await;
}

/// A file somebody has just changed is asked about again, though it is the one in use: what is there may be half a copy.
#[tokio::test(start_paused = true)]
async fn a_file_that_still_changes_is_not_gone_on_with() {
    let scratch = Scratch::new("several-still-changes");
    let data = scratch.path();
    let id = thesis_and_an_older_copy(data).await;
    let ana = started(data);
    drop(signed_in::window(&ana, id).await.unwrap());
    std::fs::copy(file(data, "Thesis copy.claudia"), file(data, "Thesis.claudia")).unwrap();
    let refused = ana
        .go_on_with(id, "Thesis.claudia", owned(&["Thesis copy.claudia"]))
        .await;
    assert_eq!(refused, Err(ChoiceRefusal::Changed));
    assert!(file(data, "Thesis copy.claudia").exists());
    ana.stop().await;
}

/// Files are called as their documents are, which reaches no log (coding standards §6).
#[tokio::test(start_paused = true)]
async fn no_files_name_is_in_what_debug_prints() {
    let scratch = Scratch::new("several-debug");
    let id = thesis_and_an_older_copy(scratch.path()).await;
    let ana = started(scratch.path());
    let files = ana.files_of(id).await.unwrap();
    let printed = format!("{files:?} {ana:?}");
    assert!(
        printed.contains("in_use: true") && printed.contains("FilesRead"),
        "{printed}"
    );
    assert!(!printed.contains("Thesis"), "{printed}");
    ana.stop().await;
}

/// A document whose only file is damaged offers nothing to choose: it is left out of the list, as before (D3099).
#[tokio::test(start_paused = true)]
async fn a_document_whose_only_file_is_damaged_is_not_listed() {
    let scratch = Scratch::new("several-only-damaged");
    let data = scratch.path();
    let id = thesis_and_an_older_copy(data).await;
    std::fs::remove_file(file(data, "Thesis copy.claudia")).unwrap();
    let mut damaged = std::fs::read(file(data, "Thesis.claudia")).unwrap();
    damaged.extend_from_slice(b"damaged\nmore\n");
    std::fs::write(file(data, "Thesis.claudia"), damaged).unwrap();
    let ana = started(data);
    assert!(signed_in::window(&ana, id).await.is_err());
    assert_eq!(ana.overviews(Duration::from_secs(5)).await, []);
    ana.stop().await;
}

/// A name with no room for a number, taken in "Set aside" already: the file cannot be moved, which is said, and stays.
#[tokio::test(start_paused = true)]
async fn a_file_whose_name_is_too_long_to_be_numbered_stays() {
    let scratch = Scratch::new("several-long-name");
    let data = scratch.path();
    let id = thesis_and_an_older_copy(data).await;
    let long = format!("{}.claudia", "a".repeat(247));
    std::fs::rename(file(data, "Thesis copy.claudia"), file(data, &long)).unwrap();
    std::fs::create_dir(file(data, "Set aside")).unwrap();
    std::fs::write(file(data, "Set aside").join(&long), "from last week").unwrap();
    let ana = started(data);
    let refused = ana.go_on_with(id, "Thesis.claudia", owned(&[&long])).await;
    assert_eq!(refused, Err(ChoiceRefusal::CannotBeSetAside));
    assert!(file(data, &long).exists());
    assert_eq!(names(&file(data, "Set aside")), [long]);
    ana.stop().await;
}

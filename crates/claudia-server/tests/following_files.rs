//! The documents follow the files of the working folder while the program runs (Taiga #1210, D3225–D3227): a file a person
//! puts into it, renames, takes out or replaces by yesterday's backup.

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

use claudia_core::storage::Store;
use claudia_server::Error;
use claudia_server::documents::{Documents, FetchEnded};
use claudia_server::host::{AttachedWindow, RequestToken, TextEdit, WindowEvent, WindowGone};
use claudia_server::program::{DataFolder, DocumentId};
use common::Scratch;
use new_document::new_document;

/// Longer than a file must stay the same before it counts (D3225). The tests stop the runtime's clock and move it on by this,
/// so that nothing waits.
const SETTLED: Duration = Duration::from_millis(1100);

/// The documents of the data folder at `data`, opened as the program opens them at its start.
fn started(data: &Path) -> Documents {
    let documents = Documents::new(DataFolder::lock(data).unwrap()).with_password_cost(PasswordCost::cheap());
    documents.open_all().unwrap();
    documents
}

/// Looks at the working folder, and again once what came has settled.
async fn looked(documents: &Documents) {
    documents.look_again().await.unwrap();
    tokio::time::advance(SETTLED).await;
    documents.look_again().await.unwrap();
}

/// Creates "Thesis" with `text` typed in it, and returns its window, still typing.
async fn typed(documents: &Documents, text: &str) -> AttachedWindow {
    let window = documents.create(new_document("Ana", "Thesis")).await.unwrap();
    type_at_the_head(&window, text).await;
    window
}

async fn type_at_the_head(window: &AttachedWindow, text: &str) {
    let edit = TextEdit {
        after: None,
        remove: None,
        text: text.to_owned(),
    };
    window.replace_text(RequestToken("1".to_owned()), edit).await.unwrap();
}

/// The text a window attached now is shown.
async fn text_of(documents: &Documents, id: DocumentId) -> String {
    let window = signed_in::window(documents, id).await.unwrap();
    let text = window.shown_text().await.unwrap();
    let chunks = text.paragraphs.iter().flat_map(|paragraph| &paragraph.chunks);
    chunks.map(|chunk| chunk.text.as_str()).collect()
}

/// The names in the front page's list, `None` for a document that did not say its name.
async fn listed(documents: &Documents) -> Vec<Option<String>> {
    let overviews = documents.overviews(Duration::from_secs(5)).await;
    overviews
        .into_iter()
        .map(|(_, overview)| overview.and_then(|known| known.name))
        .collect()
}

/// Why `window` was let go, once it was.
async fn why_let_go(window: &mut AttachedWindow) -> WindowGone {
    let ended = async { while window.next_event().await.is_some() {} };
    tokio::time::timeout(Duration::from_secs(5), ended).await.unwrap();
    window.why_gone().await
}

/// Completes once `window` is told that the device is apart, or was as it attached.
async fn apart(window: &mut AttachedWindow) {
    if window.welcome().apart {
        return;
    }
    let told = async {
        while !matches!(
            window.next_event().await.unwrap(),
            WindowEvent::Connected { apart: true, .. }
        ) {}
    };
    tokio::time::timeout(Duration::from_secs(5), told).await.unwrap();
}

fn working(data: &Path) -> PathBuf {
    data.join("Claudia")
}

fn thesis(data: &Path) -> PathBuf {
    working(data).join("Thesis.claudia")
}

/// Ana's document "Thesis", closed: her data folder, its id and its file.
async fn anas(scratch: &Scratch, text: &str) -> (PathBuf, DocumentId) {
    let data = scratch.path().join("ana");
    let ana = started(&data);
    let id = typed(&ana, text).await.document();
    ana.stop().await;
    (data, id)
}

/// Must not break: E18.13. The key risk of the story: Ben puts Ana's file into his folder, and it is not the document.
#[tokio::test(start_paused = true)]
async fn must_not_break_a_file_put_into_the_folder_opens_with_its_text_and_history() {
    let scratch = Scratch::new("follow-put");
    let (ana, id) = anas(&scratch, "Hello world").await;
    let ben = started(&scratch.path().join("ben"));
    let starts = ben.starts();
    assert_eq!(listed(&ben).await, []);
    std::fs::copy(
        thesis(&ana),
        working(&scratch.path().join("ben")).join("From Ana.claudia"),
    )
    .unwrap();
    looked(&ben).await;
    assert!(starts.has_changed().unwrap(), "the place connections are told of it");
    assert!(ben.here().contains(&id));
    assert_eq!(listed(&ben).await, [Some("Thesis".to_owned())]);
    assert_eq!(text_of(&ben, id).await, "Hello world");
    let mut window = signed_in::window(&ben, id).await.unwrap();
    assert!(window.history_lines(10).await.unwrap().len() >= 2);
    // Somebody may go on writing in the original: Ben is on a branch of his own until he meets another device (D3226).
    apart(&mut window).await;
    ben.stop().await;
}

/// Must not break: E18.13. A copy that is still being made, or that stalled, must not be opened half-way: a write would
/// damage it.
#[tokio::test(start_paused = true)]
async fn must_not_break_a_file_still_being_copied_is_not_opened() {
    let scratch = Scratch::new("follow-half");
    let (ana, id) = anas(&scratch, "Hello world").await;
    let whole = std::fs::read(thesis(&ana)).unwrap();
    let ben = started(&scratch.path().join("ben"));
    let copy = thesis(&scratch.path().join("ben"));
    // Its first steps are there, and half a line.
    std::fs::write(&copy, &whole[..whole.len() - 10]).unwrap();
    looked(&ben).await;
    assert!(matches!(signed_in::window(&ben, id).await, Err(Error::NoSuchDocument)));
    assert_eq!(
        std::fs::read(&copy).unwrap(),
        whole[..whole.len() - 10],
        "left as it is"
    );
    std::fs::write(&copy, &whole).unwrap();
    ben.look_again().await.unwrap();
    assert!(
        matches!(signed_in::window(&ben, id).await, Err(Error::NoSuchDocument)),
        "it may still change"
    );
    looked(&ben).await;
    assert_eq!(text_of(&ben, id).await, "Hello world");
    ben.stop().await;
}

/// What claudia writes itself is no change from outside: a window stays open while its document is saved.
#[tokio::test(start_paused = true)]
async fn a_document_that_claudia_writes_stays_open() {
    let scratch = Scratch::new("follow-own");
    let ana = started(scratch.path());
    let mut window = typed(&ana, "Hello").await;
    looked(&ana).await;
    // Ends the typing, which writes the file.
    window.shown_text().await.unwrap();
    looked(&ana).await;
    type_at_the_head(&window, "Oh ").await;
    while window.event_now().is_some() {}
    let gone = tokio::time::timeout(Duration::from_millis(50), window.why_gone()).await;
    assert!(gone.is_err(), "still open");
    ana.stop().await;
}

/// Must not break: E18.13. A person renames the file while they type: it is the same document, by the same name, open again
/// at once, and nothing typed is lost.
#[tokio::test(start_paused = true)]
async fn must_not_break_a_file_renamed_while_typing_stays_the_document_with_every_word() {
    let scratch = Scratch::new("follow-renamed");
    let ana = started(scratch.path());
    let mut window = typed(&ana, "Hello world").await;
    let id = window.document();
    // What claudia wrote as the typing began is known by now.
    ana.look_again().await.unwrap();
    std::fs::rename(thesis(scratch.path()), working(scratch.path()).join("Old.claudia")).unwrap();
    // One look is enough: it is the same file.
    ana.look_again().await.unwrap();
    assert_eq!(
        why_let_go(&mut window).await,
        WindowGone::HostEnded,
        "it connects again"
    );
    assert_eq!(text_of(&ana, id).await, "Hello world");
    assert_eq!(listed(&ana).await, [Some("Thesis".to_owned())]);
    let window = signed_in::window(&ana, id).await.unwrap();
    type_at_the_head(&window, "Oh ").await;
    ana.stop().await;
    assert!(!thesis(scratch.path()).exists(), "none is made under the old name");
}

/// A file taken out leaves the list, and a window left open on it does not bring it back; put back, it opens again.
#[tokio::test(start_paused = true)]
async fn a_file_taken_out_leaves_the_list_until_it_is_put_back() {
    let scratch = Scratch::new("follow-gone");
    // Nobody types for longer than the test takes, on a slow machine too: typing that ends would be written to the file, find
    // it gone before a look does, and say so in another way.
    std::fs::create_dir_all(scratch.path()).unwrap();
    std::fs::write(scratch.path().join("settings.toml"), "format = 1\n[locks]\nidle = 60\n").unwrap();
    let ana = started(scratch.path());
    let mut window = typed(&ana, "Hello world").await;
    let id = window.document();
    let away = scratch.path().join("away");
    std::fs::rename(thesis(scratch.path()), &away).unwrap();
    // Not at once, however often the folder is looked at: that may fall in the middle of a rename.
    for _ in 0..3 {
        ana.look_again().await.unwrap();
    }
    assert_eq!(listed(&ana).await, [Some("Thesis".to_owned())]);
    looked(&ana).await;
    assert_eq!(why_let_go(&mut window).await, WindowGone::FileGone);
    assert_eq!(listed(&ana).await, []);
    // At once: it does not wait for another device to send the document again.
    let asked = tokio::time::timeout(Duration::from_secs(5), signed_in::window(&ana, id)).await;
    assert!(matches!(asked.unwrap(), Err(Error::NoSuchDocument)));
    std::fs::rename(&away, thesis(scratch.path())).unwrap();
    looked(&ana).await;
    assert_eq!(
        text_of(&ana, id).await,
        "Hello world",
        "what was not finished is still there"
    );
    ana.stop().await;
}

/// A write to a file somebody moved is refused, but closes the document only until the file is found again.
#[tokio::test(start_paused = true)]
async fn a_write_refused_as_the_file_was_moved_does_not_close_the_document_for_good() {
    let scratch = Scratch::new("follow-refused");
    let ana = started(scratch.path());
    let mut window = typed(&ana, "Hello world").await;
    let id = window.document();
    std::fs::rename(thesis(scratch.path()), working(scratch.path()).join("Old.claudia")).unwrap();
    // Ending the typing writes to the file, which is not there.
    let _ = window.shown_text().await;
    assert_eq!(why_let_go(&mut window).await, WindowGone::HostEnded);
    // Renamed right after claudia wrote to it, it settles like a file that is new.
    looked(&ana).await;
    assert_eq!(text_of(&ana, id).await, "Hello world");
    ana.stop().await;
}

/// Must not break: E18.13. A window comes back right after a write was refused, as a browser does, before the folder is next
/// looked at: it is asked to wait, never told that the document stays closed, nor given what may be half a copy.
#[tokio::test(start_paused = true)]
async fn must_not_break_a_window_that_comes_back_before_the_next_look_waits() {
    for renamed in [true, false] {
        let scratch = Scratch::new(&format!("follow-early-{renamed}"));
        let ana = started(scratch.path());
        let mut window = typed(&ana, "Hello world").await;
        let id = window.document();
        let (file, moved) = (thesis(scratch.path()), working(scratch.path()).join("Old.claudia"));
        let whole = std::fs::read(&file).unwrap();
        if renamed {
            std::fs::rename(&file, &moved).unwrap();
        } else {
            // A copy over it that has only begun.
            std::fs::write(&file, &whole[..whole.len() / 2]).unwrap();
        }
        let _ = window.shown_text().await;
        let why = if renamed {
            WindowGone::HostEnded
        } else {
            WindowGone::FileReplaced
        };
        assert_eq!(why_let_go(&mut window).await, why);
        assert!(matches!(signed_in::window(&ana, id).await, Err(Error::FileChanging)));
        if !renamed {
            std::fs::write(&file, &whole).unwrap();
        }
        looked(&ana).await;
        assert_eq!(text_of(&ana, id).await, "Hello world");
        ana.stop().await;
    }
}

/// Must not break: E18.13. The file is out of sight for one look while a copy of it lies beside it: the document stays with its
/// own file, and what was not finished stays with it.
#[tokio::test(start_paused = true)]
async fn must_not_break_a_file_out_of_sight_for_a_moment_is_not_given_up_for_a_copy() {
    let scratch = Scratch::new("follow-copy-beside");
    let ana = started(scratch.path());
    let window = typed(&ana, "Hello").await;
    let id = window.document();
    let (file, away) = (thesis(scratch.path()), scratch.path().join("away"));
    std::fs::copy(&file, working(scratch.path()).join("Backup.claudia")).unwrap();
    looked(&ana).await;
    std::fs::rename(&file, &away).unwrap();
    ana.look_again().await.unwrap();
    std::fs::rename(&away, &file).unwrap();
    looked(&ana).await;
    type_at_the_head(&window, "Oh. ").await;
    window.shown_text().await.unwrap();
    ana.stop().await;
    let kept = std::fs::read_to_string(beside(scratch.path(), id, "file.toml")).unwrap();
    assert!(kept.contains("Thesis.claudia"), "{kept}");
}

/// A file replaced by one of the same length and time, as a sync program does that keeps both, is noticed by a look, before
/// anything is typed into the one that is gone.
#[tokio::test(start_paused = true)]
async fn a_file_replaced_by_one_that_looks_the_same_is_noticed() {
    let scratch = Scratch::new("follow-same-look");
    let (data, id) = anas(&scratch, "Hello world").await;
    let ana = started(&data);
    let mut window = signed_in::window(&ana, id).await.unwrap();
    looked(&ana).await;
    let (file, other) = (thesis(&data), scratch.path().join("other"));
    std::fs::copy(&file, &other).unwrap();
    let modified = std::fs::metadata(&file).unwrap().modified().unwrap();
    std::fs::File::options()
        .write(true)
        .open(&other)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    std::fs::rename(&other, &file).unwrap();
    looked(&ana).await;
    assert_eq!(why_let_go(&mut window).await, WindowGone::FileReplaced);
    assert_eq!(text_of(&ana, id).await, "Hello world");
    ana.stop().await;
}

/// Must not break: E18.13. Ana has "Thesis" open and puts another file in its place, an older one of the same document or
/// another document's: her window is told so, whether a look or her own typing finds it, and the file she put there is
/// not written to.
#[tokio::test(start_paused = true)]
async fn must_not_break_a_file_put_in_place_of_an_open_one_is_said_and_left_as_it_is() {
    for (same_document, typing) in [(true, false), (true, true), (false, false), (false, true)] {
        let scratch = Scratch::new(&format!("follow-replaced-{same_document}-{typing}"));
        let (data, id) = anas(&scratch, "Hello").await;
        let other = scratch.path().join("other");
        if same_document {
            std::fs::copy(thesis(&data), &other).unwrap();
        } else {
            let elsewhere = scratch.path().join("elsewhere");
            let documents = started(&elsewhere);
            typed(&documents, "Another text").await;
            documents.stop().await;
            std::fs::copy(thesis(&elsewhere), &other).unwrap();
        }
        let put = std::fs::read(&other).unwrap();
        let ana = started(&data);
        let mut window = signed_in::window(&ana, id).await.unwrap();
        type_at_the_head(&window, "Well. ").await;
        window.shown_text().await.unwrap();
        if typing {
            type_at_the_head(&window, "Oh. ").await;
        }
        std::fs::rename(&other, thesis(&data)).unwrap();
        if typing {
            // Ending the typing writes to the file.
            let _ = window.shown_text().await;
        } else {
            looked(&ana).await;
        }
        assert_eq!(why_let_go(&mut window).await, WindowGone::FileReplaced);
        assert_eq!(std::fs::read(thesis(&data)).unwrap(), put, "{same_document} {typing}");
        ana.stop().await;
    }
}

/// The file is deleted, and what is typed finds it before a look does: it may only be a rename, so the window comes again,
/// and is told once a look knows.
#[tokio::test(start_paused = true)]
async fn a_window_that_types_into_a_deleted_file_is_told_once_a_look_knows() {
    let scratch = Scratch::new("follow-deleted-typing");
    let ana = started(scratch.path());
    let mut window = typed(&ana, "Hello world").await;
    let id = window.document();
    std::fs::remove_file(thesis(scratch.path())).unwrap();
    let _ = window.shown_text().await;
    assert_eq!(why_let_go(&mut window).await, WindowGone::HostEnded);
    assert!(matches!(signed_in::window(&ana, id).await, Err(Error::FileChanging)));
    looked(&ana).await;
    assert!(matches!(signed_in::window(&ana, id).await, Err(Error::NoSuchDocument)));
    ana.stop().await;
}

/// The file is deleted while a copy of it lies beside it: the window is told that its file is gone, before the document goes
/// on with the copy.
#[tokio::test(start_paused = true)]
async fn a_window_is_told_that_its_file_is_gone_also_when_a_copy_of_it_stays() {
    let scratch = Scratch::new("follow-gone-copy");
    let (data, id) = anas(&scratch, "Hello").await;
    let ana = started(&data);
    let mut window = signed_in::window(&ana, id).await.unwrap();
    std::fs::copy(thesis(&data), working(&data).join("Backup.claudia")).unwrap();
    looked(&ana).await;
    std::fs::remove_file(thesis(&data)).unwrap();
    looked(&ana).await;
    assert_eq!(why_let_go(&mut window).await, WindowGone::FileGone);
    looked(&ana).await;
    assert_eq!(text_of(&ana, id).await, "Hello");
    ana.stop().await;
}

/// Ben's document has met other devices, and he puts a newer copy of Ana's in its place, made as she typed: that file came from
/// elsewhere too, though it still has the last step Ben had. One he only opens again did not.
#[tokio::test(start_paused = true)]
async fn a_newer_copy_put_in_place_of_a_file_came_as_a_file_too() {
    let scratch = Scratch::new("follow-newer-claims");
    let (data, id) = anas(&scratch, "Hello").await;
    let bens = scratch.path().join("ben");
    let ben = started(&bens);
    std::fs::copy(thesis(&data), thesis(&bens)).unwrap();
    looked(&ben).await;
    ben.stop().await;
    drop(ben);
    let place = beside(&bens, id, "met.toml");
    std::fs::write(&place, "format = 1\nhas_met = true\n").unwrap();
    for _ in 0..2 {
        let ben = started(&bens);
        assert_eq!(text_of(&ben, id).await, "Hello");
        ben.stop().await;
        drop(ben);
        let kept = std::fs::read_to_string(&place).unwrap();
        assert!(!kept.contains("came_as_a_file"), "{kept}");
    }

    let ana = started(&data);
    let window = signed_in::window(&ana, id).await.unwrap();
    // Only her claim is new in the file: what she types is in no step yet.
    type_at_the_head(&window, "Well. ").await;
    std::fs::copy(thesis(&data), thesis(&bens)).unwrap();
    let ben = started(&bens);
    assert_eq!(text_of(&ben, id).await, "Hello");
    ben.stop().await;
    let kept = std::fs::read_to_string(&place).unwrap();
    assert!(kept.contains("came_as_a_file = true"), "{kept}");
    ana.stop().await;
}

/// Ana, whose document met no device, puts the file Ben wrote on in place of hers: he may go on writing in his, so she writes on
/// a branch of her own from now on, as in any file from elsewhere (D3226). Putting her own backup back changes nothing of that.
#[tokio::test(start_paused = true)]
async fn a_file_somebody_else_wrote_in_put_in_place_of_ones_own_counts_as_having_met() {
    let scratch = Scratch::new("follow-came-back");
    let (data, id) = anas(&scratch, "Hello").await;
    let place = beside(&data, id, "met.toml");
    let backup = scratch.path().join("backup");
    std::fs::copy(thesis(&data), &backup).unwrap();
    let ana = started(&data);
    type_at_the_head(&signed_in::window(&ana, id).await.unwrap(), "Well. ").await;
    ana.stop().await;
    drop(ana);
    std::fs::copy(&backup, thesis(&data)).unwrap();
    let ana = started(&data);
    assert_eq!(text_of(&ana, id).await, "Hello");
    ana.stop().await;
    drop(ana);
    let kept = std::fs::read_to_string(&place).unwrap();
    assert!(kept.contains("has_met = false"), "her own backup: {kept}");

    let bens = scratch.path().join("ben");
    let ben = started(&bens);
    std::fs::copy(thesis(&data), thesis(&bens)).unwrap();
    looked(&ben).await;
    let window = signed_in::window(&ben, id).await.unwrap();
    type_at_the_head(&window, "Ben. ").await;
    ben.stop().await;
    std::fs::copy(thesis(&bens), thesis(&data)).unwrap();
    let ana = started(&data);
    apart(&mut signed_in::window(&ana, id).await.unwrap()).await;
    ana.stop().await;
}

/// The files this device keeps beside the document `id` in the data folder `data`.
fn beside(data: &Path, id: DocumentId, file: &str) -> PathBuf {
    data.join("documents").join(id.to_string()).join(file)
}

/// The file that says where Ana works in the document `id`, by the id its people records give her.
fn anas_place(data: &Path, id: DocumentId) -> PathBuf {
    let store = claudia_document_file::read(&thesis(data)).unwrap();
    let slots: Vec<_> = store
        .people()
        .unwrap()
        .key_slots
        .into_iter()
        .map(|slot| slot.bytes)
        .collect();
    let salt = claudia_server::sign_in::salt_of(id);
    let opened = claudia_encrypt::open_key_slot(&slots, salt, "Ana", signed_in::PASSWORD).unwrap();
    let claudia_encrypt::KeySlotTry::Opened { slots, .. } = opened else {
        unreachable!("Ana's password opens her slot");
    };
    let ana = slots[0].1.user;
    beside(data, id, &format!("place-{ana:016x}.toml"))
}

/// Must not break: E18.13. Ana puts yesterday's backup back, claudia running or not: she sees yesterday's text, types on,
/// and nothing she had beside the newer file gets into it.
#[tokio::test(start_paused = true)]
async fn must_not_break_yesterdays_backup_shows_yesterdays_text() {
    for running in [true, false] {
        let scratch = Scratch::new(&format!("follow-backup-{running}"));
        let (data, id) = anas(&scratch, "Hello").await;
        let backup = scratch.path().join("backup");
        std::fs::copy(thesis(&data), &backup).unwrap();
        let ana = started(&data);
        let window = signed_in::window(&ana, id).await.unwrap();
        type_at_the_head(&window, "Well. ").await;
        window.shown_text().await.unwrap();
        // And typing that is not finished.
        type_at_the_head(&window, "Oh. ").await;
        let replica = std::fs::read(beside(&data, id, "replica.toml")).unwrap();
        let ana = if running {
            std::fs::copy(&backup, thesis(&data)).unwrap();
            looked(&ana).await;
            ana
        } else {
            ana.stop().await;
            drop((window, ana));
            std::fs::copy(&backup, thesis(&data)).unwrap();
            // As if where she works were on a branch the backup does not know.
            let place = "format = 1\nbranch = \"000000000000000000000000000000ab-7\"\n";
            std::fs::write(anas_place(&data, id), place).unwrap();
            started(&data)
        };
        assert_eq!(text_of(&ana, id).await, "Hello", "running: {running}");
        let window = signed_in::window(&ana, id).await.unwrap();
        type_at_the_head(&window, "Now ").await;
        assert_ne!(
            std::fs::read(beside(&data, id, "replica.toml")).unwrap(),
            replica,
            "the old one vouched for steps that are gone"
        );
        ana.stop().await;
        drop((window, ana));
        let ana = started(&data);
        assert_eq!(text_of(&ana, id).await, "Now Hello");
        ana.stop().await;
        let place = std::fs::read_to_string(anas_place(&data, id)).unwrap_or_default();
        assert!(!place.contains("000000000000000000000000000000ab"), "{place}");
        let met = std::fs::read_to_string(beside(&data, id, "met.toml")).unwrap_or_default();
        assert!(running || met.contains("has_met = true"), "{met}");
    }
}

/// Ben has read Ana's file, apart, and puts a newer copy of it in its place: he sees the newer text, not the one his own
/// branch would have started from.
#[tokio::test(start_paused = true)]
async fn a_newer_copy_put_in_place_of_one_only_read_shows_the_newer_text() {
    for running in [true, false] {
        let scratch = Scratch::new(&format!("follow-newer-{running}"));
        let (data, id) = anas(&scratch, "Hello").await;
        let bens = scratch.path().join("ben");
        let ben = started(&bens);
        std::fs::copy(thesis(&data), thesis(&bens)).unwrap();
        looked(&ben).await;
        apart(&mut signed_in::window(&ben, id).await.unwrap()).await;
        assert_eq!(text_of(&ben, id).await, "Hello");

        let ana = started(&data);
        type_at_the_head(&signed_in::window(&ana, id).await.unwrap(), "Well. ").await;
        ana.stop().await;
        drop(ana);
        let ben = if running {
            std::fs::copy(thesis(&data), thesis(&bens)).unwrap();
            looked(&ben).await;
            ben
        } else {
            ben.stop().await;
            drop(ben);
            std::fs::copy(thesis(&data), thesis(&bens)).unwrap();
            started(&bens)
        };
        assert_eq!(text_of(&ben, id).await, "Well. Hello", "running: {running}");
        ben.stop().await;
    }
}

/// Ben's copy was made while Ana typed: that it came as a file is kept until he meets another device, so that her claim is
/// let go then, however often he opens it before (D3228).
#[tokio::test(start_paused = true)]
async fn that_a_document_came_as_a_file_is_kept_until_it_met_another_device() {
    let scratch = Scratch::new("follow-came-as-file");
    let data = scratch.path().join("ana");
    let ana = started(&data);
    let window = typed(&ana, "Hello").await;
    let id = window.document();
    let bens = scratch.path().join("ben");
    let ben = started(&bens);
    std::fs::copy(thesis(&data), thesis(&bens)).unwrap();
    looked(&ben).await;
    assert_eq!(text_of(&ben, id).await, "", "Ana's unfinished words are not in it");
    ben.stop().await;
    drop(ben);
    let ben = started(&bens);
    apart(&mut signed_in::window(&ben, id).await.unwrap()).await;
    ben.stop().await;
    let place = std::fs::read_to_string(beside(&bens, id, "met.toml")).unwrap();
    assert!(place.contains("came_as_a_file = true"), "{place}");
    ana.stop().await;
    let place = std::fs::read_to_string(beside(&data, id, "met.toml")).unwrap_or_default();
    assert!(!place.contains("came_as_a_file"), "{place}");
}

/// A backup that keeps its time, as Windows and sync programs copy, put back between two looks, looks as the file did at the
/// look before: the document knows its own file better, and follows it.
#[tokio::test(start_paused = true)]
async fn a_backup_with_its_old_time_put_back_right_after_typing_is_noticed() {
    let scratch = Scratch::new("follow-old-time");
    let (data, id) = anas(&scratch, "Hello").await;
    let backup = scratch.path().join("backup");
    std::fs::copy(thesis(&data), &backup).unwrap();
    let modified = std::fs::metadata(thesis(&data)).unwrap().modified().unwrap();
    let ana = started(&data);
    let mut window = signed_in::window(&ana, id).await.unwrap();
    looked(&ana).await;
    type_at_the_head(&window, "Well. ").await;
    window.shown_text().await.unwrap();
    std::fs::copy(&backup, thesis(&data)).unwrap();
    let file = std::fs::File::options().write(true).open(thesis(&data)).unwrap();
    file.set_modified(modified).unwrap();
    drop(file);
    looked(&ana).await;
    assert_eq!(why_let_go(&mut window).await, WindowGone::FileReplaced);
    assert_eq!(text_of(&ana, id).await, "Hello");
    ana.stop().await;
}

/// A document whose file could not be opened is opened once another file is there, without a restart.
#[tokio::test(start_paused = true)]
async fn a_document_that_could_not_be_opened_opens_from_another_file() {
    let scratch = Scratch::new("follow-refused-file");
    let (data, id) = anas(&scratch, "Hello world").await;
    let whole = std::fs::read(thesis(&data)).unwrap();
    // Whole lines, the last of which is none of claudia's.
    std::fs::write(
        thesis(&data),
        [&whole[..], b"{\"t\":\"nonsense\"}\n", &whole[..]].concat(),
    )
    .unwrap();
    let ana = started(&data);
    assert!(matches!(signed_in::window(&ana, id).await, Err(Error::Document(_))));
    looked(&ana).await;
    assert!(matches!(signed_in::window(&ana, id).await, Err(Error::Document(_))));
    std::fs::write(thesis(&data), &whole).unwrap();
    looked(&ana).await;
    assert!(ana.connection(id).is_some(), "opened without anyone asking for it");
    assert_eq!(text_of(&ana, id).await, "Hello world");
    ana.stop().await;
}

/// A window waits for a document that was accepted and does not come, and a person puts its file into the folder: it opens
/// from there.
#[tokio::test(start_paused = true)]
async fn a_window_waiting_for_a_document_is_answered_from_a_file_put_into_the_folder() {
    let scratch = Scratch::new("follow-waiting");
    let (ana, id) = anas(&scratch, "Hello world").await;
    let ben = Arc::new(started(&scratch.path().join("ben")));
    let fetching = tokio::spawn({
        let ben = Arc::clone(&ben);
        async move { ben.fetch(id).await }
    });
    while ben.here().is_empty() {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    let waiting = tokio::spawn({
        let ben = Arc::clone(&ben);
        async move { signed_in::window(&ben, id).await.map(|window| window.document()) }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    std::fs::copy(thesis(&ana), thesis(&scratch.path().join("ben"))).unwrap();
    looked(&ben).await;
    let answered = tokio::time::timeout(Duration::from_secs(5), waiting).await.unwrap();
    assert_eq!(answered.unwrap().unwrap(), id);
    assert_eq!(fetching.await.unwrap(), FetchEnded::LookAgain);
    assert_eq!(ben.fetch(id).await, FetchEnded::Here);
    ben.stop().await;
}

/// Its file is put into the folder, and no look has found it settled: fetching the document looks, and finds it here.
#[tokio::test(start_paused = true)]
async fn a_document_fetched_whose_file_just_settled_is_here() {
    let scratch = Scratch::new("follow-fetched");
    let (ana, id) = anas(&scratch, "Hello world").await;
    let ben = started(&scratch.path().join("ben"));
    std::fs::copy(thesis(&ana), thesis(&scratch.path().join("ben"))).unwrap();
    assert_eq!(ben.fetch(id).await, FetchEnded::LookAgain, "it may be half a copy");
    tokio::time::sleep(Duration::from_secs(2)).await;
    let fetched = tokio::time::timeout(Duration::from_secs(5), ben.fetch(id)).await;
    assert_eq!(fetched.unwrap(), FetchEnded::Here);
    ben.stop().await;
}

/// Without anyone asking for the list, a file that comes is noticed; and following ends with the program.
#[tokio::test(start_paused = true)]
async fn files_are_followed_by_themselves_until_the_program_stops() {
    let scratch = Scratch::new("follow-itself");
    let (ana, id) = anas(&scratch, "Hello world").await;
    let ben = Arc::new(started(&scratch.path().join("ben")));
    let mut starts = ben.starts();
    let following = tokio::spawn({
        let ben = Arc::clone(&ben);
        async move { ben.follow_files().await }
    });
    std::fs::copy(thesis(&ana), thesis(&scratch.path().join("ben"))).unwrap();
    tokio::time::timeout(Duration::from_secs(10), starts.changed())
        .await
        .unwrap()
        .unwrap();
    assert!(ben.here().contains(&id));
    ben.stop().await;
    tokio::time::timeout(Duration::from_secs(5), following)
        .await
        .unwrap()
        .unwrap();
}

/// Must not break: E18.13. The whole working folder is away for a moment, as on a drive that was taken out: that is not every
/// document taken out one by one. They stay, and go on once the folder is back.
#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn must_not_break_documents_stay_while_the_working_folder_cannot_be_read() {
    let scratch = Scratch::new("follow-no-folder");
    let ana = Arc::new(started(scratch.path()));
    let mut window = typed(&ana, "Hello world").await;
    let id = window.document();
    let following = tokio::spawn({
        let ana = Arc::clone(&ana);
        async move { ana.follow_files().await }
    });
    let away = scratch.path().join("drive");
    std::fs::rename(working(scratch.path()), &away).unwrap();
    // Two looks of its own, on the stopped clock, and two asked for.
    tokio::time::sleep(Duration::from_millis(4200)).await;
    assert!(ana.look_again().await.is_err() && ana.look_again().await.is_err());
    // Ending the typing could not write to the file: its window comes again by itself, and is asked to wait.
    let _ = window.shown_text().await;
    assert_eq!(why_let_go(&mut window).await, WindowGone::HostEnded);
    assert!(matches!(signed_in::window(&ana, id).await, Err(Error::FileChanging)));
    assert_eq!(listed(&ana).await, [None], "listed, its name to come");
    std::fs::rename(&away, working(scratch.path())).unwrap();
    looked(&ana).await;
    assert_eq!(text_of(&ana, id).await, "Hello world");
    ana.stop().await;
    following.await.unwrap();
}

/// What this device keeps of the file is damaged: the document is refused, and nothing is written over.
#[tokio::test(start_paused = true)]
async fn a_damaged_last_step_keeps_the_document_closed_and_is_left_as_it_is() {
    let scratch = Scratch::new("follow-damaged");
    let (data, id) = anas(&scratch, "Hello").await;
    let kept = beside(&data, id, "file.toml");
    let damaged = "format = 1\nname = \"Thesis.claudia\"\nlast_step = \"yesterday\"\n";
    std::fs::write(&kept, damaged).unwrap();
    let ana = started(&data);
    assert!(matches!(signed_in::window(&ana, id).await, Err(Error::Document(_))));
    ana.stop().await;
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), damaged);
}

/// Where the last step cannot be kept beside the file, as it is only there to notice a backup, the document closes and opens as
/// ever.
#[tokio::test(start_paused = true)]
async fn a_last_step_that_cannot_be_kept_harms_no_document() {
    let scratch = Scratch::new("follow-no-last-step");
    let (data, id) = anas(&scratch, "Hello").await;
    let ana = started(&data);
    let window = signed_in::window(&ana, id).await.unwrap();
    type_at_the_head(&window, "Oh. ").await;
    let kept = beside(&data, id, "file.toml");
    std::fs::remove_file(&kept).unwrap();
    std::fs::create_dir(&kept).unwrap();
    ana.stop().await;
    drop((window, ana));
    std::fs::remove_dir(&kept).unwrap();
    let ana = started(&data);
    assert_eq!(text_of(&ana, id).await, "Oh. Hello");
    ana.stop().await;
}

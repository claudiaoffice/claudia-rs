//! A document's folder beside its store: the author id kept, a new opening id at every opening, and the list of
//! openings not closed cleanly (D3074, Taiga #1041).

mod common;

use claudia_server::program::DocumentFolder;
use common::Scratch;

/// Must not break: E18.2. The key risk of the program's ids: a restarted program that drew a new author, or used an
/// opening id again, would show one person as two or give one id to two steps (D3074).
#[test]
fn must_not_break_a_restart_keeps_the_author_and_draws_a_new_opening() {
    let scratch = Scratch::new("restart");
    let first = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    let second = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    assert_eq!(first.author(), second.author());
    assert_ne!(first.opening(), second.opening());
}

/// Must not break: E18.2. The key risk of crash recovery's list: an opening lost from it leaves its claims, which
/// refuse the person's own typing until the longest time (D3074, Taiga #1045).
#[test]
fn must_not_break_an_opening_not_closed_cleanly_is_listed_after_a_restart() {
    let scratch = Scratch::new("listed");
    let mut crashed = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    crashed.add_this_opening().unwrap();
    drop(crashed);
    let next = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    let again = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    assert_eq!(next.not_closed_cleanly().len(), 1);
    assert_eq!(next.not_closed_cleanly(), again.not_closed_cleanly());
    assert!(!next.not_closed_cleanly().contains(&next.opening()));
}

#[test]
fn an_opening_is_listed_only_once() {
    let scratch = Scratch::new("once");
    let mut folder = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    folder.add_this_opening().unwrap();
    folder.add_this_opening().unwrap();
    let next = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    assert_eq!(next.not_closed_cleanly(), [folder.opening()]);
}

#[test]
fn openings_removed_once_recovered_stay_removed() {
    let scratch = Scratch::new("removed");
    let mut first = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    first.add_this_opening().unwrap();
    let mut second = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    second.add_this_opening().unwrap();
    let mut third = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    third.add_this_opening().unwrap();
    third.remove_openings(&[first.opening(), second.opening()]).unwrap();
    assert_eq!(third.not_closed_cleanly(), [third.opening()]);
    let fourth = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    assert_eq!(fourth.not_closed_cleanly(), [third.opening()]);
}

/// The document's store is one file, the one that travels; its saved session is a file beside it (D3086, D3088).
#[test]
fn the_store_is_one_file_with_the_saved_session_beside_it() {
    let scratch = Scratch::new("store");
    let folder = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    assert_eq!(folder.file(), scratch.path().join("Letter.claudia"));
    assert_eq!(folder.session(), scratch.path().join("session"));
}

#[test]
fn a_file_of_a_newer_format_is_refused_and_left_as_it_is() {
    let scratch = Scratch::new("newer");
    DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    let file = scratch.path().join("author.toml");
    let newer = "format = 2\nauthors = []\n";
    std::fs::write(&file, newer).unwrap();
    let error = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap_err();
    assert!(
        matches!(error, claudia_server::Error::NewerFormat { found: 2, .. }),
        "{error}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), newer);
}

#[test]
fn a_file_the_program_did_not_write_is_refused() {
    for (name, text) in [
        ("author.toml", "format = 1\nauthor = \"12\"\n"),
        ("author.toml", "format = 1\nauthor = \"zzzzzzzzzzzzzzzz\"\n"),
        ("author.toml", "author = \"0000000000000012\"\n"),
        ("author.toml", "format = 0\nauthor = \"0000000000000012\"\n"),
        (
            "author.toml",
            "format = 1\nauthor = \"0000000000000012\"\nnick = \"Ann\"\n",
        ),
        ("openings.toml", "format = 1\nnot_closed_cleanly = [\"1\"]\n"),
        ("openings.toml", "format = 1\nnot_closed_cleanly = [\n"),
    ] {
        let scratch = Scratch::new("corrupt");
        std::fs::create_dir_all(scratch.path()).unwrap();
        std::fs::write(scratch.path().join(name), text).unwrap();
        let error = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap_err();
        assert!(
            matches!(error, claudia_server::Error::Corrupt { .. }),
            "{name}: {text}: {error}"
        );
    }
}

#[test]
fn the_files_are_readable_text() {
    let scratch = Scratch::new("text");
    let mut folder = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    folder.add_this_opening().unwrap();
    let author = std::fs::read_to_string(scratch.path().join("author.toml")).unwrap();
    let openings = std::fs::read_to_string(scratch.path().join("openings.toml")).unwrap();
    assert!(author.starts_with("format = 1\nauthor = \""), "{author}");
    let digits = format!("{:016x}", u64::from_be_bytes(folder.opening().to_bytes()));
    assert_eq!(openings, format!("format = 1\nnot_closed_cleanly = [\"{digits}\"]\n"));
}

#[test]
fn an_id_with_a_sign_is_refused() {
    let scratch = Scratch::new("signed");
    std::fs::create_dir_all(scratch.path()).unwrap();
    std::fs::write(
        scratch.path().join("author.toml"),
        "format = 1\nauthor = \"+00000000000001f\"\n",
    )
    .unwrap();
    let error = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap_err();
    assert!(matches!(error, claudia_server::Error::Corrupt { .. }), "{error}");
}

//! A document's folder beside its store: a new opening id at every opening, and the list of the openings made here
//! (D3074, D3206, Taiga #1041).

mod common;

use claudia_core::replication::AuthorId;
use claudia_server::program::DocumentFolder;
use common::Scratch;

const ANA: AuthorId = AuthorId(7);

/// Must not break: E18.2. The key risk of the program's ids: a restarted program that used an opening id again would give
/// one id to two steps (D3074).
#[test]
fn must_not_break_a_restart_draws_a_new_opening() {
    let scratch = Scratch::new("restart");
    let first = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    let second = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    assert_ne!(first.opening(), second.opening());
}

/// Must not break: E18.2. The key risk of crash recovery's list: an opening lost from it leaves its claims, which
/// refuse the person's own typing until the longest time (D3074, Taiga #1045).
#[test]
fn must_not_break_an_opening_not_closed_cleanly_is_listed_after_a_restart() {
    let scratch = Scratch::new("listed");
    let mut crashed = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    crashed.signed_in(ANA).unwrap();
    drop(crashed);
    let next = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    let again = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    assert_eq!(next.not_closed_cleanly().len(), 1);
    assert_eq!(next.not_closed_cleanly(), again.not_closed_cleanly());
    assert!(!next.not_closed_cleanly().contains(&next.opening()));
}

#[test]
fn an_opening_is_listed_only_once_and_the_next_gets_an_id_of_its_own() {
    let scratch = Scratch::new("once");
    let mut folder = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    let first = folder.next_opening().unwrap();
    assert_eq!(folder.next_opening().unwrap(), first, "nobody signed in yet");
    folder.signed_in(ANA).unwrap();
    folder.signed_in(ANA).unwrap();
    let next = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    assert_eq!(next.not_closed_cleanly(), [first]);
    assert_ne!(folder.next_opening().unwrap(), first);
}

/// Ben, who signs in after Ana's crash, recovers nothing of hers: it waits for her (D3188).
#[test]
fn openings_that_crashed_wait_for_their_user_and_stay_closed_once_recovered() {
    let scratch = Scratch::new("removed");
    let open = || {
        let mut folder = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
        folder.opens().unwrap();
        folder
    };
    let mut first = open();
    first.signed_in(ANA).unwrap();
    let mut second = open();
    assert!(second.is_after_a_crash());
    second.notice_crashes().unwrap();
    second.signed_in(AuthorId(8)).unwrap();
    assert_eq!(second.crashed_openings_of(AuthorId(8)), []);
    second.closes().unwrap();
    let mut third = open();
    assert!(!third.is_after_a_crash(), "that was noticed");
    assert_eq!(third.crashed_openings_of(ANA), [first.opening()]);
    third.signed_in(ANA).unwrap();
    third.close_openings(&[first.opening()]).unwrap();
    assert_eq!(third.not_closed_cleanly(), [third.opening()]);
    assert!(third.made_here(second.opening()) && third.made_here_by(first.opening(), ANA));
    assert!(!third.made_here_by(second.opening(), ANA));
}

/// A document that was only passed on begins no opening, which would be of no use to anybody (D3267).
#[test]
fn a_document_nobody_signed_in_to_has_no_opening() {
    let scratch = Scratch::new("nobodys");
    let mut folder = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    folder.opens().unwrap();
    folder.closes().unwrap();
    let next = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    assert!(!next.made_here(folder.opening()) && !next.is_after_a_crash());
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
    let file = scratch.path().join("openings.toml");
    let newer = "format = 2\nopened = []\n";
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
        ("replica.toml", "format = 1\nreplica = \"12\"\n"),
        ("replica.toml", "format = 1\nreplica = \"zzzzzzzzzzzzzzzz\"\n"),
        ("replica.toml", "format = 1\nreplica = \"+00000000000001f\"\n"),
        ("replica.toml", "replica = \"0000000000000012\"\n"),
        ("replica.toml", "format = 0\nreplica = \"0000000000000012\"\n"),
        (
            "replica.toml",
            "format = 1\nreplica = \"0000000000000012\"\nnick = \"Ann\"\n",
        ),
        (
            "openings.toml",
            "format = 1\n[[openings]]\nid = \"1\"\nstate = \"running\"\n",
        ),
        (
            "openings.toml",
            "format = 1\n[[openings]]\nid = \"00000000000000000000000000000012\"\nstate = \"gone\"\n",
        ),
        (
            "openings.toml",
            "format = 1\n[[openings]]\nid = \"00000000000000000000000000000012\"\nuser = \"Ana\"\nstate = \"closed\"\n",
        ),
        ("openings.toml", "format = 1\nopenings = [\n"),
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
    folder.opens().unwrap();
    folder.signed_in(ANA).unwrap();
    let openings = std::fs::read_to_string(scratch.path().join("openings.toml")).unwrap();
    let digits = format!("{:x}", folder.opening());
    assert_eq!(
        openings,
        format!(
            "format = 1\nopen = true\n\n[[openings]]\nid = \"{digits}\"\nuser = \"0000000000000007\"\nstate = \"running\"\n"
        )
    );
}

/// Passed over, it would have the document meet the others as if for the first time.
#[test]
fn a_file_of_whom_the_document_met_that_the_program_did_not_write_is_refused() {
    let scratch = Scratch::new("met-corrupt");
    let folder = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    for more in [
        "to_let_go = [\"x\"]\n",
        "[also_wrote]\nbranch = \"x\"\nauthor = \"0000000000000007\"\n",
        "[also_wrote]\nbranch = \"000000000000000000000000000000ab-1f\"\nauthor = \"Ben\"\n",
    ] {
        std::fs::write(
            scratch.path().join("met.toml"),
            format!("format = 1\nhas_met = true\n{more}"),
        )
        .unwrap();
        let read = folder.met();
        assert!(
            matches!(read, Err(claudia_server::Error::Corrupt { .. })),
            "{more}: {read:?}"
        );
    }
}

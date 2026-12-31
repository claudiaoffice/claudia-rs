//! The saved session's file beside the document's (D3088): its format, and what the store does with one it cannot
//! read.

use claudia_core::replication::AuthorId;
use claudia_core::storage::Store;
use claudia_document_file::Error;

use super::{AUTHOR, Folder};

#[test]
fn the_saved_session_names_its_format_and_holds_the_sealed_session() {
    let folder = Folder::new("session-format");
    folder.open().save_session(b"pic").unwrap();
    assert_eq!(
        std::fs::read_to_string(folder.session()).unwrap(),
        "{\"claudia\":4,\"kind\":\"saved-session\",\"b\":\"cGlj\"}\n"
    );
}

#[test]
fn a_saved_session_of_a_newer_format_is_refused_and_left_as_it_is() {
    let folder = Folder::new("session-newer");
    let store = folder.open();
    let newer = b"{\"claudia\":5,\"kind\":\"saved-session\",\"sealed\":\"x\"}\n";
    std::fs::write(folder.session(), newer).unwrap();
    assert!(matches!(store.session(), Err(Error::NewerFormat { found: 5, .. })));
    assert_eq!(std::fs::read(folder.session()).unwrap(), newer);
    std::fs::write(
        folder.session(),
        b"{\"claudia\":2,\"kind\":\"saved-session\",\"b\":\"cGlj\"}",
    )
    .unwrap();
    assert!(matches!(store.session(), Err(Error::OlderFormat { found: 2, .. })));
}

#[test]
fn a_saved_session_that_is_not_this_stores_is_refused() {
    let folder = Folder::new("session-other");
    let store = folder.open();
    for bytes in [
        &b"{\"claudia\":4,\"kind\":\"document-store\",\"b\":\"cGlj\"}"[..],
        b"{\"claudia\":4,\"kind\":\"saved-session\",\"b\":\"cGl\"}",
        b"{\"claudia\":4,\"kind\":\"saved-session\",\"b\":\"cGlj\",\"more\":1}",
        b"cddr",
    ] {
        std::fs::write(folder.session(), bytes).unwrap();
        assert!(matches!(store.session(), Err(Error::Corrupt { .. })));
    }
}

/// A saved session that cannot be read, written or forgotten, for a reason other than its absence, is an error, not
/// "no saved session".
#[test]
fn a_saved_session_the_store_cannot_reach_is_an_error_not_an_absent_one() {
    let folder = Folder::new("session-unreachable");
    let mut store = folder.open();
    std::fs::create_dir_all(folder.session().join("in-the-way")).unwrap();
    assert!(matches!(store.session(), Err(Error::Io { .. })));
    assert!(matches!(store.clear_session(), Err(Error::Io { .. })));
    let error = store.save_session(b"typing").unwrap_err();
    assert!(error.to_string().starts_with(&folder.0.display().to_string()));
    assert!(std::error::Error::source(&error).is_some());
}

/// What Ana left unfinished is there for her alone, also once the store was opened again (D3188); and the session file a
/// crash left half written goes.
#[test]
fn each_author_has_a_saved_session_of_their_own() {
    let folder = Folder::new("session-of-each");
    let mut store = folder.open();
    store.use_session_of(AUTHOR).unwrap();
    store.save_session(b"Ana's").unwrap();
    store.use_session_of(AuthorId(8)).unwrap();
    assert_eq!(store.session().unwrap(), None);
    store.save_session(b"Ben's").unwrap();
    drop(store);
    let half_written = folder.0.join("session-0000000000000007.tmp");
    std::fs::write(&half_written, b"{").unwrap();
    let mut store = folder.open();
    assert_eq!(store.session().unwrap(), None);
    store.use_session_of(AUTHOR).unwrap();
    assert_eq!(store.session().unwrap().as_deref(), Some(&b"Ana's"[..]));
    assert!(!half_written.exists());
    store.clear_session().unwrap();
    store.use_session_of(AuthorId(8)).unwrap();
    assert_eq!(store.session().unwrap().as_deref(), Some(&b"Ben's"[..]));
}

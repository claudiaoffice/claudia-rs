//! A document's file among a person's own files (D3220, D3223): made only under a free name, never made by opening, and
//! never written to once somebody else changed it.

use claudia_document_file::{Error, document_in};

use super::*;

/// The error of appending a step to `store`, which must refuse it.
fn refused(store: &mut JsonLinesStore) -> Error {
    store.append(sealed(ANA, 9)).unwrap_err()
}

#[test]
fn a_file_is_made_only_under_a_free_name() {
    let folder = Folder::new("make-taken");
    std::fs::create_dir_all(&folder.0).unwrap();
    std::fs::write(folder.file(), "somebody's own words").unwrap();
    let error = JsonLinesStore::make(&folder.file(), dot(ANA, 1)).unwrap_err();
    assert!(
        matches!(&error, Error::Io { source, .. } if source.kind() == std::io::ErrorKind::AlreadyExists),
        "{error}"
    );
    assert_eq!(std::fs::read(folder.file()).unwrap(), b"somebody's own words");
}

/// Must not break: E18.13. The key risk of one file per document: a document whose file a person deleted must not come
/// back as an empty one.
#[test]
fn must_not_break_opening_a_missing_file_fails_and_makes_nothing() {
    let folder = Folder::new("open-missing");
    std::fs::create_dir_all(&folder.0).unwrap();
    let error = JsonLinesStore::open(folder.file(), folder.session()).unwrap_err();
    assert!(
        matches!(&error, Error::Io { source, .. } if source.kind() == std::io::ErrorKind::NotFound),
        "{error}"
    );
    assert!(!folder.file().exists());
}

/// Must not break: E18.13. The key risk of a file a person can reach: what another program wrote into it must not be cut
/// off by the store's next line.
#[test]
fn must_not_break_lines_somebody_else_added_are_never_cut_off() {
    let folder = Folder::new("others-lines");
    let mut store = folder.open();
    store.append(sealed(ANA, 1)).unwrap();
    let mut others = std::fs::read(folder.file()).unwrap();
    others.extend_from_slice(b"somebody else's line\n");
    std::fs::write(folder.file(), &others).unwrap();
    let error = refused(&mut store);
    assert!(matches!(error, Error::Changed { .. }), "{error}");
    assert!(error.to_string().contains("claudia did not write"), "{error}");
    assert_eq!(std::fs::read(folder.file()).unwrap(), others);
}

/// On every system: what is typed must not go into a file the person moved away.
#[test]
fn a_file_moved_away_is_not_written_to() {
    let folder = Folder::new("moved-away");
    let mut store = folder.open();
    store.append(sealed(ANA, 1)).unwrap();
    let away = folder.0.join("away");
    std::fs::rename(folder.file(), &away).unwrap();
    let kept = std::fs::read(&away).unwrap();
    let error = refused(&mut store);
    assert!(matches!(error, Error::Changed { .. }), "{error}");
    assert!(!folder.file().exists());
    assert_eq!(std::fs::read(&away).unwrap(), kept);
}

#[test]
fn a_file_of_the_same_length_that_ends_otherwise_is_not_written_to() {
    let folder = Folder::new("others-ending");
    let mut store = folder.open();
    store.append(sealed(ANA, 1)).unwrap();
    let mut others = std::fs::read(folder.file()).unwrap();
    let last = others.len() - 4;
    others[last] ^= 1;
    std::fs::write(folder.file(), &others).unwrap();
    let error = refused(&mut store);
    assert!(matches!(error, Error::Changed { .. }), "{error}");
    assert_eq!(std::fs::read(folder.file()).unwrap(), others);
}

/// On Linux and macOS a deleted or replaced file can still be written to by a program that has it open: the words would
/// go nowhere, unsaid.
#[cfg(unix)]
#[test]
fn a_file_deleted_or_replaced_by_its_own_copy_is_not_written_to() {
    let folder = Folder::new("replaced-file");
    let mut store = folder.open();
    store.append(sealed(ANA, 1)).unwrap();
    let copy = folder.0.join("copy");
    std::fs::copy(folder.file(), &copy).unwrap();
    std::fs::remove_file(folder.file()).unwrap();
    let error = refused(&mut store);
    assert!(matches!(error, Error::Changed { .. }), "{error}");
    assert!(!folder.file().exists());
    std::fs::rename(&copy, folder.file()).unwrap();
    let kept = std::fs::read(folder.file()).unwrap();
    let error = refused(&mut store);
    assert!(matches!(error, Error::Changed { .. }), "{error}");
    assert!(error.to_string().contains("claudia did not write"), "{error}");
    assert_eq!(std::fs::read(folder.file()).unwrap(), kept);
}

#[test]
fn a_file_names_its_document_without_being_opened() {
    let folder = Folder::new("first-step");
    let mut store = folder.open();
    assert_eq!(document_in(&folder.file()).unwrap(), None);
    store.append_lock(lock(BEN, 1)).unwrap();
    // Not by its first step, which may not be the creating one in a file that somebody changed.
    store.append(sealed(BEN, 1)).unwrap();
    store.append(sealed(ANA, 1)).unwrap();
    assert_eq!(store.document(), dot(ANA, 1));
    assert_eq!(document_in(&folder.file()).unwrap(), Some(dot(ANA, 1)));
}

/// What a crash leaves as a document is created: the first line, or the creating step's, cut short at any byte.
#[test]
fn a_file_cut_short_before_its_first_step_was_whole_has_none() {
    let folder = Folder::new("first-step-torn");
    folder.open().append(sealed(ANA, 1)).unwrap();
    let whole = std::fs::read(folder.file()).unwrap();
    for end in 0..whole.len() {
        std::fs::write(folder.file(), &whole[..end]).unwrap();
        assert_eq!(document_in(&folder.file()).unwrap(), None, "cut at {end}");
    }
}

#[test]
fn a_file_that_is_no_document_has_no_first_step_but_an_error() {
    let folder = Folder::new("first-step-other");
    drop(folder.open());
    let header = std::fs::read(folder.file()).unwrap();
    std::fs::write(folder.file(), "{\"claudia\":99,\"kind\":\"document-store\"}\n").unwrap();
    assert!(matches!(document_in(&folder.file()), Err(Error::NewerFormat { .. })));
    std::fs::write(folder.file(), "a letter").unwrap();
    assert!(matches!(document_in(&folder.file()), Err(Error::Corrupt { .. })));
    // Cut short, but by no crash as a document of this format was created: another word stands before the id.
    let word = header.windows(4).position(|bytes| bytes == b"\"id\"").unwrap();
    let other = [&header[..word], b"\"ix"].concat();
    std::fs::write(folder.file(), other).unwrap();
    assert!(document_in(&folder.file()).is_err());
    // Not read to its end: a file with no line feed may be of any size.
    std::fs::write(folder.file(), vec![b'x'; 1 << 20]).unwrap();
    assert!(matches!(document_in(&folder.file()), Err(Error::Corrupt { .. })));
    let damaged = [header.as_slice(), b"damaged\n", b"more\n"].concat();
    std::fs::write(folder.file(), damaged).unwrap();
    assert!(matches!(
        document_in(&folder.file()),
        Err(Error::Damaged { line: 2, .. })
    ));
    std::fs::remove_file(folder.file()).unwrap();
    assert!(matches!(document_in(&folder.file()), Err(Error::Io { .. })));
}

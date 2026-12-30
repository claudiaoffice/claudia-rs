//! How the store in one file meets a crash, damage, and files that are newer or not its own (D3087).

use claudia_core::replication::VersionVector;
use claudia_core::storage::{BlobAddress, DroppedKeySlot, Store};
use claudia_document_file::{Error, FILE_FORMAT, JsonLinesStore};

use super::people::{key_slot, people_record};
use super::{ANA, Folder, dot, lock, sealed};

/// The lines a store with one step, one lock entry pruned, one blob, one people record and one key
/// slot dropped has, as format 4 says; the CRCs were worked
/// out apart from this code, by a few lines of Python.
const FORMAT_4: &str = concat!(
    "{\"claudia\":4,\"kind\":\"document-store\",\"id\":\"0000000000000000000000000000a11a-1\"}\n",
    "{\"t\":\"step\",\"id\":{\"o\":\"0000000000000000000000000000a11a\",\"n\":1},\"b\":\"AQIB\",\"crc\":\"aaad1265\"}\n",
    "{\"t\":\"lock\",\"id\":{\"o\":\"0000000000000000000000000000a11a\",\"n\":1},\"b\":\"AwA=\",\"crc\":\"7460952c\"}\n",
    "{\"t\":\"prune\",\"ids\":[{\"o\":\"0000000000000000000000000000a11a\",\"n\":1}],\"floor\":\"Zmxvb3I=\",\"crc\":\"9172f27f\"}\n",
    "{\"t\":\"blob\",\"address\":\"a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5\",",
    "\"b\":\"cGlj\",\"crc\":\"270fcb23\"}\n",
    "{\"t\":\"people\",\"hash\":\"b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6\",\"b\":\"QW5h\",\"crc\":\"d10f99f3\"}\n",
    "{\"t\":\"key-slot\",\"hash\":\"c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7\",\"b\":\"AQID\",\"crc\":\"7690cbcf\"}\n",
    "{\"t\":\"drop-key-slots\",\"slots\":[{\"hash\":\"c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7\"}],\"crc\":\"090e2469\"}\n",
);

#[test]
fn the_bytes_of_file_format_4_do_not_change() {
    let folder = Folder::new("format-3");
    let mut store = folder.open();
    store.append(sealed(ANA, 1)).unwrap();
    store.append_lock(lock(ANA, 1)).unwrap();
    store.prune_locks(&[dot(ANA, 1)], b"floor").unwrap();
    store.put_blob(BlobAddress([0xa5; 32]), b"pic").unwrap();
    store.add_people_record(people_record(0xb6, b"Ana")).unwrap();
    store.add_key_slot(key_slot(0xc7)).unwrap();
    store
        .drop_key_slots(&[DroppedKeySlot {
            hash: key_slot(0xc7).hash,
            code: None,
        }])
        .unwrap();
    assert_eq!(FILE_FORMAT, 4);
    assert_eq!(std::fs::read_to_string(folder.file()).unwrap(), FORMAT_4);
    drop(store);
    let reopened = folder.open();
    assert_eq!(reopened.locks().unwrap(), []);
    assert_eq!(reopened.blob(&BlobAddress([0xa5; 32])).unwrap(), Some(b"pic".to_vec()));
}

/// A store in `folder` with two steps.
fn two_steps(folder: &Folder) -> Vec<u8> {
    let mut store = folder.open();
    store.append(sealed(ANA, 1)).unwrap();
    store.append(sealed(ANA, 2)).unwrap();
    std::fs::read(folder.file()).unwrap()
}

fn steps(store: &JsonLinesStore) -> usize {
    store.missing_from(&VersionVector::default()).unwrap().len()
}

fn open_error(folder: &Folder) -> Error {
    JsonLinesStore::open(folder.file(), folder.session()).unwrap_err()
}

/// A crash during an append leaves part of its line, or zeros where the file system had not written it yet: opening
/// passes over it, and the next append writes in its place.
#[test]
fn a_torn_last_line_is_passed_over_and_cut_off_at_the_next_write() {
    for (test, tail) in [
        ("torn-part", &b"{\"t\":\"step\",\"id\":{\"o\":\"0000"[..]),
        ("torn-zeros", &[0; 300][..]),
        ("torn-unended", &b"{\"t\":\"step\"}"[..]),
    ] {
        let folder = Folder::new(test);
        let whole = two_steps(&folder);
        let mut torn = whole.clone();
        torn.extend_from_slice(tail);
        std::fs::write(folder.file(), &torn).unwrap();
        let mut store = folder.open();
        assert_eq!(steps(&store), 2, "{test}");
        assert_eq!(std::fs::read(folder.file()).unwrap(), torn, "opening changes nothing");
        store.append(sealed(ANA, 3)).unwrap();
        assert_eq!(std::fs::read(folder.file()).unwrap(), three_steps(test), "{test}");
    }
}

/// The bytes of a file with three steps, written without a crash, in a folder named after `test`.
fn three_steps(test: &str) -> Vec<u8> {
    let folder = Folder::new(&format!("{test}-three-steps"));
    two_steps(&folder);
    folder.open().append(sealed(ANA, 3)).unwrap();
    std::fs::read(folder.file()).unwrap()
}

/// The last line whole but changed looks as a torn one does: it is passed over. D3074 makes that harmless.
#[test]
fn a_last_line_cut_short_by_its_line_feed_is_torn() {
    let folder = Folder::new("torn-line-feed");
    let mut whole = two_steps(&folder);
    whole.pop();
    std::fs::write(folder.file(), &whole).unwrap();
    assert_eq!(steps(&folder.open()), 1);
}

#[test]
fn a_damaged_line_with_a_good_one_after_it_is_refused_and_left_as_it_is() {
    let folder = Folder::new("damaged");
    let mut damaged = two_steps(&folder);
    let second_line = damaged.iter().position(|&byte| byte == b'\n').unwrap() + 1;
    damaged[second_line + 40] ^= 0x01;
    std::fs::write(folder.file(), &damaged).unwrap();
    let error = open_error(&folder);
    assert!(matches!(error, Error::Damaged { line: 2, .. }));
    assert!(error.to_string().ends_with("line 2 is damaged"));
    assert_eq!(std::fs::read(folder.file()).unwrap(), damaged);
}

#[test]
fn a_file_of_a_newer_format_is_refused_and_left_as_it_is_with_its_temporary_file() {
    let folder = Folder::new("newer");
    two_steps(&folder);
    let newer = b"{\"claudia\":5,\"kind\":\"document-store\",\"cipher\":\"x\"}\nwhatever 5 holds\n";
    std::fs::write(folder.file(), newer).unwrap();
    let temporary = folder.0.join("document.jsonl.tmp");
    std::fs::write(&temporary, b"half").unwrap();
    let error = open_error(&folder);
    assert!(matches!(error, Error::NewerFormat { found: 5, .. }));
    assert!(error.to_string().contains("format 5, newer than format 4"));
    assert_eq!(std::fs::read(folder.file()).unwrap(), newer);
    assert!(temporary.exists());
}

/// Must not break: E18.14. The key risk of a new format: a document of an older version looks damaged or gone.
#[test]
fn must_not_break_a_file_of_an_older_version_says_so_and_is_left_as_it_is() {
    let folder = Folder::new("older");
    two_steps(&folder);
    let older = b"{\"claudia\":3,\"kind\":\"document-store\"}\n";
    std::fs::write(folder.file(), older).unwrap();
    let refused = [
        open_error(&folder),
        claudia_document_file::document_in(&folder.file()).unwrap_err(),
        claudia_document_file::read(&folder.file()).unwrap_err(),
    ];
    for error in refused {
        assert!(matches!(error, Error::OlderFormat { found: 3, .. }));
        assert!(error.to_string().contains("an older version of claudia made this file"));
    }
    assert_eq!(std::fs::read(folder.file()).unwrap(), older);
}

#[test]
fn a_file_that_is_not_this_stores_is_refused() {
    for (test, bytes) in [
        ("empty", &b""[..]),
        ("other-kind", &b"{\"claudia\":4,\"kind\":\"saved-session\"}\n"[..]),
        ("not-json", &b"cdst\x01\x00"[..]),
    ] {
        let folder = Folder::new(test);
        std::fs::create_dir_all(&folder.0).unwrap();
        std::fs::write(folder.file(), bytes).unwrap();
        assert!(matches!(open_error(&folder), Error::Corrupt { .. }), "{test}");
    }
}

/// Somebody changed the number of one, perhaps: who reads what stands on them tells which is right (D3274). By its id the first is given.
#[test]
fn a_step_found_twice_is_given_twice() {
    let folder = Folder::new("twice");
    let mut twice = two_steps(&folder);
    let second_line = twice.iter().position(|&byte| byte == b'\n').unwrap() + 1;
    let line = twice[second_line..].iter().position(|&byte| byte == b'\n').unwrap() + 1;
    twice.extend_from_within(second_line..second_line + line);
    std::fs::write(folder.file(), &twice).unwrap();
    let store = folder.open();
    assert_eq!(steps(&store), 3);
    assert_eq!(store.step(dot(ANA, 1)).unwrap(), Some(sealed(ANA, 1)));
}

#[test]
fn a_step_already_here_is_not_appended_again() {
    let folder = Folder::new("again-appended");
    let mut store = folder.open();
    store.append(sealed(ANA, 1)).unwrap();
    let error = store.append(sealed(ANA, 1)).unwrap_err();
    assert!(matches!(error, Error::Refused { .. }));
    assert!(
        error
            .to_string()
            .ends_with("a step is kept twice; the file is as it was")
    );
    drop(store);
    assert_eq!(steps(&folder.open()), 1);
}

/// A crash tears one line at the most, as each line before it was on the disk before the next was written: a bad line
/// with any line after it, good or bad, is damage.
#[test]
fn two_bad_lines_at_the_end_are_damage_not_a_torn_tail() {
    let folder = Folder::new("two-bad-lines");
    let mut damaged = two_steps(&folder);
    damaged.extend_from_slice(b"{\"t\":\"step\"}\n{\"t\":\"st");
    std::fs::write(folder.file(), &damaged).unwrap();
    assert!(matches!(open_error(&folder), Error::Damaged { line: 4, .. }));
    assert_eq!(std::fs::read(folder.file()).unwrap(), damaged);
}

/// Two stores on one file would each cut off the other's lines: the second opening is refused while the first is open,
/// under any spelling of the file's path, and allowed again once the first is dropped. The file stays readable, so it
/// can be copied while it is open (D3087).
#[test]
fn a_file_open_already_is_refused_until_its_store_is_dropped() {
    let folder = Folder::new("open-already");
    let first = folder.open();
    let error = open_error(&folder);
    assert!(matches!(error, Error::AlreadyOpen { .. }));
    assert!(error.to_string().ends_with("the file is open already"));
    std::fs::create_dir(folder.0.join("sub")).unwrap();
    for spelling in [
        folder.0.join(".").join("document.jsonl"),
        folder.0.join("sub").join("..").join("document.jsonl"),
    ] {
        let opened = JsonLinesStore::open(&spelling, folder.session());
        assert!(
            matches!(opened, Err(Error::AlreadyOpen { .. })),
            "{}",
            spelling.display()
        );
    }
    assert!(std::fs::read(folder.file()).unwrap().starts_with(b"{\"claudia\":4"));
    drop(first);
    drop(folder.open());
}

/// An opening that fails holds the file no longer than it takes.
#[test]
fn a_failed_opening_leaves_the_file_free() {
    let folder = Folder::new("failed-opening");
    std::fs::create_dir_all(&folder.0).unwrap();
    std::fs::write(folder.file(), b"{\"claudia\":5,\"kind\":\"document-store\"}\n").unwrap();
    assert!(matches!(open_error(&folder), Error::NewerFormat { .. }));
    assert!(matches!(open_error(&folder), Error::NewerFormat { .. }));
}

#[test]
fn temporary_files_a_crash_left_are_no_part_of_the_store() {
    let folder = Folder::new("temporary");
    two_steps(&folder);
    let temporaries = [folder.0.join("document.jsonl.tmp"), folder.0.join("session.tmp")];
    for temporary in &temporaries {
        std::fs::write(temporary, b"half a st").unwrap();
    }
    assert_eq!(steps(&folder.open()), 2);
    assert!(temporaries.iter().all(|temporary| !temporary.exists()));
}

#[test]
fn a_blob_kept_twice_is_refused() {
    let folder = Folder::new("blob-twice");
    folder.open().put_blob(BlobAddress([3; 32]), b"picture").unwrap();
    let mut twice = std::fs::read(folder.file()).unwrap();
    let second_line = twice.iter().position(|&byte| byte == b'\n').unwrap() + 1;
    twice.extend_from_within(second_line..);
    std::fs::write(folder.file(), &twice).unwrap();
    assert!(matches!(open_error(&folder), Error::Corrupt { reason, .. } if reason.contains("blob")));
}

/// A folder in the way of the temporary file is no temporary file: opening says so, and deletes nothing.
#[test]
fn a_folder_where_the_temporary_file_goes_is_an_error() {
    let folder = Folder::new("temporary-folder");
    two_steps(&folder);
    std::fs::create_dir(folder.0.join("document.jsonl.tmp")).unwrap();
    assert!(matches!(open_error(&folder), Error::Io { .. }));
}

#[test]
fn a_file_shorter_than_the_store_wrote_it_is_not_written_to() {
    let folder = Folder::new("shorter");
    let whole = two_steps(&folder);
    let mut store = folder.open();
    std::fs::write(folder.file(), &whole[..whole.len() - 10]).unwrap();
    assert!(matches!(store.append(sealed(ANA, 3)), Err(Error::Changed { .. })));
    assert!(
        matches!(store.step(dot(ANA, 2)), Err(Error::Io { .. })),
        "its line is cut short"
    );
}

#[test]
fn a_line_changed_while_the_store_is_open_is_an_error() {
    let folder = Folder::new("changed");
    let mut whole = two_steps(&folder);
    let store = folder.open();
    let at = whole.len() - 20;
    whole[at] ^= 0x01;
    std::fs::write(folder.file(), &whole).unwrap();
    let error = store.step(dot(ANA, 2)).unwrap_err();
    assert!(matches!(error, Error::Corrupt { .. }));
    assert!(error.to_string().ends_with("a line changed since the store was opened"));
    assert!(std::error::Error::source(&error).is_none());
    assert!(store.step(dot(ANA, 1)).is_ok());
}

/// A line replaced while the store is open by a whole record of another type, its CRC right, is an error too: the store
/// reads at each line's place only the type it found there. A step's line and a lock entry's have the same length here.
#[test]
fn a_line_replaced_by_another_record_while_the_store_is_open_is_an_error() {
    let folder = Folder::new("replaced");
    let mut store = folder.open();
    store.append(sealed(ANA, 1)).unwrap();
    store.append_lock(lock(ANA, 1)).unwrap();
    let lines: Vec<&str> = FORMAT_4.lines().collect();
    let header = lines[0].len() + 1;
    let (step, lock_line) = (lines[1].as_bytes(), lines[2].as_bytes());
    assert_eq!(step.len(), lock_line.len());
    let mut swapped = std::fs::read(folder.file()).unwrap();
    let second = header + step.len() + 1;
    swapped[header..header + step.len()].copy_from_slice(lock_line);
    swapped[second..second + step.len()].copy_from_slice(step);
    std::fs::write(folder.file(), &swapped).unwrap();
    assert!(matches!(store.step(dot(ANA, 1)), Err(Error::Corrupt { .. })));
    assert!(matches!(store.locks(), Err(Error::Corrupt { .. })));
}

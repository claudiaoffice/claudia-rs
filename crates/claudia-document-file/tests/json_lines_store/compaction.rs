//! Compaction of the document's file at opening (D3087), and what a crash or a failure during it leaves.

use claudia_core::storage::{BlobAddress, SealedLock, Store};

use super::{ANA, BEN, Folder, dot, lock, sealed};

/// A lock entry of 400 KB, so that a few of them pruned make more than 1 MiB of dead lines.
fn big_lock(counter: u64) -> SealedLock {
    SealedLock {
        id: dot(ANA, counter),
        bytes: vec![7; 400_000],
    }
}

/// A store in `folder` with a step, a blob, three big lock entries pruned and one small one kept; the file's length.
fn with_dead_lines(folder: &Folder) -> u64 {
    let mut store = folder.open();
    store.append(sealed(ANA, 1)).unwrap();
    for counter in 1..=3 {
        store.append_lock(big_lock(counter)).unwrap();
    }
    store.put_blob(BlobAddress([1; 32]), b"picture").unwrap();
    store.append_lock(lock(BEN, 1)).unwrap();
    store.prune_locks(&[dot(ANA, 1), dot(ANA, 2)], b"first floor").unwrap();
    store.prune_locks(&[dot(ANA, 3)], b"floor").unwrap();
    store.append_lock(late_lock()).unwrap();
    length(folder)
}

/// A lock entry under an id the last prune named, appended after it: compaction keeps it after that prune, or the
/// prune would take it away at the next opening.
fn late_lock() -> SealedLock {
    SealedLock {
        id: dot(ANA, 3),
        bytes: vec![8],
    }
}

fn length(folder: &Folder) -> u64 {
    std::fs::metadata(folder.file()).unwrap().len()
}

/// What a store with the lines of [`with_dead_lines`] holds, compacted or not.
fn holds_the_live_lines(folder: &Folder) {
    let store = folder.open();
    assert_eq!(store.step(dot(ANA, 1)).unwrap(), Some(sealed(ANA, 1)));
    assert_eq!(store.locks().unwrap(), [lock(BEN, 1), late_lock()]);
    assert_eq!(store.lock_floor().unwrap(), Some(b"floor".to_vec()));
    assert_eq!(store.blob(&BlobAddress([1; 32])).unwrap(), Some(b"picture".to_vec()));
}

#[test]
fn dead_lines_past_a_mebibyte_and_a_quarter_of_the_file_are_compacted_at_opening() {
    let folder = Folder::new("compacted");
    let before = with_dead_lines(&folder);
    assert!(before > 1_500_000);
    let mut store = folder.open();
    assert!(length(&folder) < 1_000, "{} bytes left", length(&folder));
    store.append(sealed(ANA, 2)).unwrap();
    drop(store);
    holds_the_live_lines(&folder);
    assert_eq!(folder.open().step(dot(ANA, 2)).unwrap(), Some(sealed(ANA, 2)));
}

/// The file is a person's: compacting it keeps who may read it, and a link in its place leads to the same file as before
/// (D3223).
#[cfg(unix)]
#[test]
fn must_not_break_compaction_keeps_the_files_permissions_and_a_link_to_it() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("compacted-link");
    let before = with_dead_lines(&folder);
    let elsewhere = folder.0.join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    let real = elsewhere.join("real.claudia");
    std::fs::rename(folder.file(), &real).unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::os::unix::fs::symlink(&real, folder.file()).unwrap();
    std::fs::write(elsewhere.join("real.claudia.tmp"), "what a crash left").unwrap();
    holds_the_live_lines(&folder);
    assert!(std::fs::symlink_metadata(folder.file()).unwrap().is_symlink());
    let compacted = std::fs::metadata(&real).unwrap();
    assert!(compacted.len() < before);
    assert_eq!(compacted.permissions().mode() & 0o777, 0o600);
    assert!(!elsewhere.join("real.claudia.tmp").exists());
}

/// The file's bytes before and after opening it.
fn opened(folder: &Folder) -> (Vec<u8>, Vec<u8>) {
    let before = std::fs::read(folder.file()).unwrap();
    drop(folder.open());
    (before, std::fs::read(folder.file()).unwrap())
}

/// Less than 1 MiB dead is not worth a rewrite, though it is most of the file.
#[test]
fn a_file_with_less_than_a_mebibyte_dead_is_not_compacted() {
    let folder = Folder::new("not-compacted-small");
    let mut store = folder.open();
    store.append_lock(big_lock(1)).unwrap();
    store.prune_locks(&[dot(ANA, 1)], b"floor").unwrap();
    drop(store);
    let (before, after) = opened(&folder);
    assert_eq!(after, before);
}

/// More than 1 MiB dead is not worth a rewrite either while it is less than a quarter of the file.
#[test]
fn a_file_with_less_than_a_quarter_dead_is_not_compacted() {
    let folder = Folder::new("not-compacted-big");
    let mut store = folder.open();
    store.put_blob(BlobAddress([2; 32]), &vec![9; 5_000_000]).unwrap();
    for counter in 1..=3 {
        store.append_lock(big_lock(counter)).unwrap();
    }
    store
        .prune_locks(&[dot(ANA, 1), dot(ANA, 2), dot(ANA, 3)], b"floor")
        .unwrap();
    drop(store);
    let (before, after) = opened(&folder);
    assert_eq!(after, before);
}

/// A prune a later prune replaced is dead too, with the floor it held.
#[test]
fn prunes_replaced_by_later_ones_are_compacted() {
    let folder = Folder::new("replaced-prunes");
    let mut store = folder.open();
    store.append(sealed(ANA, 1)).unwrap();
    for _ in 0..3 {
        store.prune_locks(&[], &vec![5; 400_000]).unwrap();
    }
    drop(store);
    let (before, after) = opened(&folder);
    assert!(
        after.len() * 2 < before.len(),
        "{} of {} bytes left",
        after.len(),
        before.len()
    );
    assert_eq!(folder.open().lock_floor().unwrap(), Some(vec![5; 400_000]));
}

/// A crash before the compacted file was renamed into place leaves the old file whole, and the temporary file, which
/// the next opening deletes.
#[test]
fn a_crash_during_compaction_leaves_the_file_as_it_was() {
    let folder = Folder::new("compaction-crash");
    with_dead_lines(&folder);
    let temporary = folder.0.join("document.jsonl.tmp");
    std::fs::write(&temporary, b"{\"claudia\":4,\"kind\":\"document-store\"}\n{\"t\":\"st").unwrap();
    holds_the_live_lines(&folder);
    assert!(!temporary.exists());
}

/// A compaction that cannot write its temporary file leaves the file as it was, and the store opens as before.
#[cfg(unix)]
#[test]
fn a_compaction_that_fails_leaves_the_file_as_it_was() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("compaction-fails");
    let before = with_dead_lines(&folder);
    let writable = std::fs::metadata(&folder.0).unwrap().permissions();
    std::fs::set_permissions(&folder.0, std::fs::Permissions::from_mode(0o555)).unwrap();
    // A user the system lets write anyway, such as root, cannot see this failure.
    let unwritable = std::fs::write(folder.0.join("probe"), b"").is_err();
    let mut store = folder.open();
    let after = length(&folder);
    let appended = store.append(sealed(ANA, 2));
    std::fs::set_permissions(&folder.0, writable).unwrap();
    appended.unwrap();
    drop(store);
    holds_the_live_lines(&folder);
    if unwritable {
        assert_eq!(after, before);
    }
}

/// Once the compacted file is renamed into place, the rename must reach the disk before the store takes a step: were
/// it lost to a power cut, the old file would come back without them. Opening fails instead; the next opening finds the
/// compacted file. A folder that can be written but not read lets the rename happen and its flush fail.
#[cfg(unix)]
#[test]
fn a_compaction_whose_rename_cannot_be_flushed_hands_out_no_store() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("compaction-unflushed");
    with_dead_lines(&folder);
    let readable = std::fs::metadata(&folder.0).unwrap().permissions();
    std::fs::set_permissions(&folder.0, std::fs::Permissions::from_mode(0o333)).unwrap();
    // A user the system lets read anyway, such as root, cannot see this failure.
    let unreadable = std::fs::read_dir(&folder.0).is_err();
    let opened = claudia_document_file::JsonLinesStore::open(folder.file(), folder.session());
    std::fs::set_permissions(&folder.0, readable).unwrap();
    if unreadable {
        assert!(matches!(opened, Err(claudia_document_file::Error::Io { .. })));
        assert!(length(&folder) < 1_000, "{} bytes left", length(&folder));
    }
    holds_the_live_lines(&folder);
}

/// A file all of whose steps were taken back, as somebody changed the first of them: with the lines gone, its document would be taken for one that
/// was never made, and its file be removed at the next start (D3224).
#[test]
fn must_not_break_a_file_with_no_step_left_is_not_compacted() {
    let folder = Folder::new("nothing-left");
    let mut store = folder.open();
    let large = claudia_core::storage::SealedStep {
        id: dot(ANA, 1),
        bytes: vec![7; 1_500_000],
    };
    store.append(large).unwrap();
    let all = claudia_core::storage::TakeBack {
        opening: ANA,
        record: true,
        steps: Some(0),
        locks: Some(0),
    };
    store.take_back(&all).unwrap();
    drop(store);
    drop(folder.open());
    assert!(length(&folder) > 1_500_000);
    let document = claudia_document_file::document_in(&folder.file()).unwrap();
    assert_eq!(document, Some(dot(ANA, 1)));
}

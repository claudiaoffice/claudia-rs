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
    length(folder)
}

fn length(folder: &Folder) -> u64 {
    std::fs::metadata(folder.file()).unwrap().len()
}

/// What a store with the lines of [`with_dead_lines`] holds, compacted or not.
fn holds_the_live_lines(folder: &Folder) {
    let store = folder.open();
    assert_eq!(store.step(dot(ANA, 1)).unwrap(), Some(sealed(ANA, 1)));
    assert_eq!(store.locks().unwrap(), [lock(BEN, 1)]);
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

#[test]
fn a_file_with_few_dead_lines_is_not_compacted() {
    let folder = Folder::new("not-compacted");
    let mut store = folder.open();
    store.append_lock(big_lock(1)).unwrap();
    store.append_lock(lock(BEN, 1)).unwrap();
    store.prune_locks(&[dot(BEN, 1)], b"floor").unwrap();
    drop(store);
    let before = std::fs::read(folder.file()).unwrap();
    drop(folder.open());
    assert_eq!(std::fs::read(folder.file()).unwrap(), before);
}

/// A crash before the compacted file was renamed into place leaves the old file whole, and the temporary file, which
/// the next opening deletes.
#[test]
fn a_crash_during_compaction_leaves_the_file_as_it_was() {
    let folder = Folder::new("compaction-crash");
    with_dead_lines(&folder);
    let temporary = folder.0.join("document.jsonl.tmp");
    std::fs::write(&temporary, b"{\"claudia\":2,\"kind\":\"document-store\"}\n{\"t\":\"st").unwrap();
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
    if unwritable {
        assert_eq!(after, before);
        appended.unwrap();
        holds_the_live_lines(&folder);
    }
}

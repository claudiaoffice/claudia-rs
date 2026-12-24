//! Reading a file that nobody chose to work on (D3229): what a store would find in it, and not a byte changed.

use claudia_document_file::{Error, read};

use super::*;

/// Must not break: E18.13. The key risk of asking which of several files to go on with: looking at them must not change
/// them, as opening a store would tidy a torn end and what a crash left beside the file.
#[test]
fn must_not_break_reading_a_file_changes_nothing_and_needs_no_store_closed() {
    let folder = Folder::new("read");
    let mut store = folder.open();
    store.append(sealed(ANA, 1)).unwrap();
    store.append_lock(lock(ANA, 1)).unwrap();
    store.append_lock(lock(BEN, 1)).unwrap();
    store.put_blob(BlobAddress([1; 32]), b"picture").unwrap();
    store.prune_locks(&[dot(ANA, 1)], b"floor").unwrap();
    store.append(sealed(BEN, 1)).unwrap();
    let mut torn = std::fs::read(folder.file()).unwrap();
    torn.extend_from_slice(b"{\"t\":\"step\",");
    std::fs::write(folder.file(), &torn).unwrap();
    let left = folder.0.join("document.jsonl.tmp");
    std::fs::write(&left, "left by a crash").unwrap();

    let found = read(&folder.file()).unwrap();
    assert_eq!(
        found.missing_from(&VersionVector::default()).unwrap(),
        [sealed(ANA, 1), sealed(BEN, 1)]
    );
    assert_eq!(found.locks().unwrap(), [lock(BEN, 1)]);
    assert_eq!(found.lock_floor().unwrap(), Some(b"floor".to_vec()));
    assert_eq!(std::fs::read(folder.file()).unwrap(), torn);
    assert!(left.exists());
    drop(store);
}

#[test]
fn a_file_that_a_store_refuses_cannot_be_read() {
    let folder = Folder::new("read-damaged");
    let mut store = folder.open();
    store.append(sealed(ANA, 1)).unwrap();
    let whole = std::fs::read(folder.file()).unwrap();
    std::fs::write(folder.file(), [&whole[..], b"damaged\nmore\n"].concat()).unwrap();
    assert!(matches!(read(&folder.file()), Err(Error::Damaged { .. })));
    std::fs::write(folder.file(), "somebody's own words\n").unwrap();
    assert!(read(&folder.file()).is_err());
    std::fs::remove_file(folder.file()).unwrap();
    assert!(matches!(read(&folder.file()), Err(Error::Io { .. })));
}

//! The plain-file store (D3053): what every store does, what it keeps across opening, and how it meets files that
//! are cut short, newer, or not its own.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::path::{Path, PathBuf};

use claudia_core::replication::{
    AllowAll, AuthorId, Dot, Key, MakeError, OpeningId, Primitive, Primitives, Replica, Sequence, VersionVector,
};
use claudia_core::storage::{BlobAddress, MemoryStore, SealedLock, SealedStep, Store};
use claudia_document_file::{Error, FILE_FORMAT, PlainFileStore};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
const AUTHOR: AuthorId = AuthorId(7);

/// A folder of its own for one test, deleted when the test ends.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir()
            .join("claudia-document-file-tests")
            .join(format!("{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    fn step_file(&self, number: usize) -> PathBuf {
        self.0.join("steps").join(format!("{number:020}"))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dot(opening: OpeningId, counter: u64) -> Dot {
    Dot { opening, counter }
}

fn sealed(opening: OpeningId, counter: u64) -> SealedStep {
    SealedStep {
        id: dot(opening, counter),
        bytes: vec![1, 2, u8::from(counter == 1)],
    }
}

/// What every store does, whatever it keeps its steps in.
fn behaves_as_a_store<S: Store>(mut store: S)
where
    S::Error: std::fmt::Debug,
{
    let appended = [sealed(ANA, 1), sealed(BEN, 1), sealed(ANA, 2), sealed(BEN, 2)];
    for step in appended.clone() {
        store.append(step).unwrap();
    }
    assert_eq!(store.step(dot(BEN, 2)).unwrap(), Some(sealed(BEN, 2)));
    assert_eq!(store.step(dot(BEN, 3)).unwrap(), None);
    assert_eq!(
        store.missing_from(&VersionVector::default()).unwrap(),
        appended.to_vec()
    );
    let mut ana = Replica::new(ANA);
    ana.create(AUTHOR, 0, Primitives::default(), &AllowAll).unwrap();
    assert_eq!(
        store.missing_from(ana.history().version_vector()).unwrap(),
        vec![sealed(BEN, 1), sealed(ANA, 2), sealed(BEN, 2)]
    );
    let address = BlobAddress([0xa5; 32]);
    store.put_blob(address, b"picture").unwrap();
    store.put_blob(address, b"other").unwrap();
    assert_eq!(store.blob(&address).unwrap(), Some(b"picture".to_vec()));
    assert_eq!(store.blob(&BlobAddress([0; 32])).unwrap(), None);
    keeps_locks_and_a_saved_session(&mut store);
}

fn lock(opening: OpeningId, counter: u64) -> SealedLock {
    SealedLock {
        id: dot(opening, counter),
        bytes: vec![3, u8::from(counter == 2)],
    }
}

/// Lock entries appended and pruned with a floor, and a saved session saved and forgotten (D3032, D3028).
fn keeps_locks_and_a_saved_session<S: Store>(store: &mut S)
where
    S::Error: std::fmt::Debug,
{
    for entry in [lock(ANA, 1), lock(BEN, 1), lock(ANA, 2)] {
        store.append_lock(entry).unwrap();
    }
    assert_eq!(store.lock_floor().unwrap(), None);
    store.prune_locks(&[dot(ANA, 1), dot(BEN, 7)], b"floor").unwrap();
    assert_eq!(store.locks().unwrap(), [lock(BEN, 1), lock(ANA, 2)]);
    assert_eq!(store.lock_floor().unwrap(), Some(b"floor".to_vec()));
    store.append_lock(lock(BEN, 2)).unwrap();
    assert_eq!(store.locks().unwrap(), [lock(BEN, 1), lock(ANA, 2), lock(BEN, 2)]);
    assert_eq!(store.session().unwrap(), None);
    store.save_session(b"one").unwrap();
    store.save_session(b"two").unwrap();
    assert_eq!(store.session().unwrap(), Some(b"two".to_vec()));
    store.clear_session().unwrap();
    store.clear_session().unwrap();
    assert_eq!(store.session().unwrap(), None);
    store.save_session(b"left").unwrap();
}

#[test]
fn the_store_in_memory_behaves_as_a_store() {
    behaves_as_a_store(MemoryStore::default());
}

#[test]
fn the_plain_file_store_behaves_as_a_store() {
    let folder = Folder::new("behaves");
    behaves_as_a_store(PlainFileStore::open(&folder.0).unwrap());
}

#[test]
fn the_plain_file_store_keeps_its_steps_and_blobs_when_opened_again() {
    let folder = Folder::new("again");
    behaves_as_a_store(PlainFileStore::open(&folder.0).unwrap());
    let store = PlainFileStore::open(&folder.0).unwrap();
    assert_eq!(store.missing_from(&VersionVector::default()).unwrap().len(), 4);
    assert_eq!(store.step(dot(ANA, 2)).unwrap(), Some(sealed(ANA, 2)));
    assert_eq!(store.blob(&BlobAddress([0xa5; 32])).unwrap(), Some(b"picture".to_vec()));
    assert_eq!(store.locks().unwrap(), [lock(BEN, 1), lock(ANA, 2), lock(BEN, 2)]);
    assert_eq!(store.lock_floor().unwrap(), Some(b"floor".to_vec()));
    assert_eq!(store.session().unwrap(), Some(b"left".to_vec()));
}

/// A saved session that cannot be read or forgotten, for a reason other than its absence, is an error, not "no saved
/// session".
#[test]
fn a_saved_session_the_store_cannot_reach_is_an_error_not_an_absent_one() {
    let folder = Folder::new("unreachable-session");
    let mut store = PlainFileStore::open(&folder.0).unwrap();
    std::fs::create_dir_all(folder.0.join("session").join("in-the-way")).unwrap();
    assert!(store.session().is_err());
    assert!(store.clear_session().is_err());
}

fn typing(after: Option<Dot>, text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("text"),
        after,
        text: text.to_owned(),
    }])
}

fn words(replica: &Replica<PlainFileStore>) -> String {
    replica
        .content()
        .text(&Key::of_document("text"))
        .map_or_else(String::new, Sequence::text)
}

#[test]
fn a_replica_opened_from_its_folder_is_the_one_that_was_stored() {
    let folder = Folder::new("replica");
    let mut ana = Replica::new(ANA);
    let creating = ana.create(AUTHOR, 0, Primitives::default(), &AllowAll).unwrap().clone();
    let hello = ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap().clone();
    let mut ben = Replica::open(BEN, PlainFileStore::open(&folder.0).unwrap(), &AllowAll).unwrap();
    ben.receive(creating, &AllowAll).unwrap();
    ben.receive(hello, &AllowAll).unwrap();
    ben.make(AUTHOR, 0, typing(Some(dot(ANA, 6)), "!"), &AllowAll).unwrap();
    let content = ben.content().clone();
    drop(ben);
    let mut ben = Replica::open(BEN, PlainFileStore::open(&folder.0).unwrap(), &AllowAll).unwrap();
    assert_eq!(words(&ben), "hello!");
    assert_eq!(ben.content(), &content);
    assert_eq!(
        ben.make(AUTHOR, 0, Primitives::default(), &AllowAll).unwrap().id,
        dot(BEN, 2)
    );
}

#[test]
fn a_step_whose_file_could_not_be_written_did_not_happen() {
    let folder = Folder::new("failed");
    let mut ana = Replica::open(ANA, PlainFileStore::open(&folder.0).unwrap(), &AllowAll).unwrap();
    ana.create(AUTHOR, 0, Primitives::default(), &AllowAll).unwrap();
    ana.make(AUTHOR, 0, typing(None, "a"), &AllowAll).unwrap();
    // A folder where the next step's file goes makes renaming into place fail.
    std::fs::create_dir(folder.step_file(3)).unwrap();
    let MakeError::Store(error) = ana.make(AUTHOR, 0, typing(None, "b"), &AllowAll).unwrap_err() else {
        panic!("nothing holds what it touches");
    };
    assert!(matches!(&error, Error::Io { path, .. } if *path == folder.step_file(3)));
    assert!(std::error::Error::source(&error).is_some());
    assert_eq!(words(&ana), "a");
    std::fs::remove_dir(folder.step_file(3)).unwrap();
    assert_eq!(
        ana.make(AUTHOR, 0, typing(None, "c"), &AllowAll).unwrap().id,
        dot(ANA, 3)
    );
    let opened = Replica::open(ANA, PlainFileStore::open(&folder.0).unwrap(), &AllowAll).unwrap();
    assert_eq!(words(&opened), "ca");
}

/// A store in `folder` with two steps.
fn two_steps(folder: &Folder) {
    let mut store = PlainFileStore::open(&folder.0).unwrap();
    store.append(sealed(ANA, 1)).unwrap();
    store.append(sealed(ANA, 2)).unwrap();
}

fn open_error(folder: &Folder) -> Error {
    PlainFileStore::open(&folder.0).unwrap_err()
}

#[test]
fn a_temporary_file_a_crash_left_is_no_part_of_the_store() {
    let folder = Folder::new("temporary");
    two_steps(&folder);
    let temporary = folder.step_file(3).with_extension("tmp");
    std::fs::write(&temporary, b"half a st").unwrap();
    let store = PlainFileStore::open(&folder.0).unwrap();
    assert_eq!(store.missing_from(&VersionVector::default()).unwrap().len(), 2);
    assert!(!temporary.exists());
}

/// Changes the bytes of the second step's file with `change`.
fn change_second_step(folder: &Folder, change: impl FnOnce(&mut Vec<u8>)) -> PathBuf {
    let path = folder.step_file(2);
    let mut bytes = std::fs::read(&path).unwrap();
    change(&mut bytes);
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn a_file_cut_short_is_found() {
    for length in [0, 3, 5, 13, 20] {
        let folder = Folder::new(&format!("torn-{length}"));
        two_steps(&folder);
        let path = change_second_step(&folder, |bytes| bytes.truncate(length));
        let error = open_error(&folder);
        assert!(matches!(&error, Error::Torn { path: torn } if *torn == path), "{error}");
        assert!(
            error.to_string().ends_with("the file is not as long as it says"),
            "{error}"
        );
    }
}

#[test]
fn a_file_of_a_newer_format_is_refused_and_left_as_it_is() {
    let folder = Folder::new("newer");
    two_steps(&folder);
    let newer = FILE_FORMAT + 1;
    let path = change_second_step(&folder, |bytes| bytes[4..6].copy_from_slice(&newer.to_le_bytes()));
    let before = std::fs::read(&path).unwrap();
    let error = open_error(&folder);
    assert!(matches!(&error, Error::NewerFormat { path: refused, found } if *refused == path && *found == newer));
    assert!(error.to_string().contains("newer than format 1"));
    assert!(std::error::Error::source(&error).is_none());
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn a_store_of_a_newer_format_keeps_its_temporary_files() {
    let folder = Folder::new("newer-temporary");
    two_steps(&folder);
    change_second_step(&folder, |bytes| {
        bytes[4..6].copy_from_slice(&(FILE_FORMAT + 1).to_le_bytes());
    });
    let temporary = folder.step_file(3).with_extension("tmp");
    std::fs::write(&temporary, b"a newer step").unwrap();
    assert!(matches!(open_error(&folder), Error::NewerFormat { .. }));
    assert!(temporary.exists());
}

#[test]
fn a_file_longer_than_it_says_is_found() {
    let folder = Folder::new("longer");
    two_steps(&folder);
    let path = change_second_step(&folder, |bytes| bytes.push(0));
    let error = open_error(&folder);
    assert!(matches!(&error, Error::Torn { path: torn } if *torn == path), "{error}");
    assert!(
        error.to_string().ends_with("the file is not as long as it says"),
        "{error}"
    );
}

fn corrupt_reason(folder: &Folder) -> &'static str {
    match open_error(folder) {
        Error::Corrupt { reason, .. } => reason,
        other => panic!("not corrupt: {other}"),
    }
}

/// The files of format 1 do not change without a new format number.
#[test]
fn the_bytes_of_file_format_1_do_not_change() {
    let folder = Folder::new("golden");
    let mut store = PlainFileStore::open(&folder.0).unwrap();
    store.append(sealed(ANA, 1)).unwrap();
    let address = BlobAddress([0x01; 32]);
    store.put_blob(address, b"pic").unwrap();
    let step: &[u8] = &[
        b'c', b'd', b's', b't', 1, 0, 19, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xa1, 0x1a, 0, 0, 0, 0, 0, 0, 0, 1, 1,
        2, 1,
    ];
    assert_eq!(std::fs::read(folder.step_file(1)).unwrap(), step);
    let blob: &[u8] = &[b'c', b'd', b'b', b'l', 1, 0, 3, 0, 0, 0, 0, 0, 0, 0, b'p', b'i', b'c'];
    assert_eq!(std::fs::read(blob_file(&folder.0, &address)).unwrap(), blob);
}

#[test]
fn a_blob_file_among_the_steps_is_refused() {
    let folder = Folder::new("blob-as-step");
    two_steps(&folder);
    let mut store = PlainFileStore::open(&folder.0).unwrap();
    let address = BlobAddress([0x02; 32]);
    store.put_blob(address, b"pic").unwrap();
    std::fs::copy(blob_file(&folder.0, &address), folder.step_file(2)).unwrap();
    assert_eq!(corrupt_reason(&folder), "it is not a file of this store");
}

/// A name, a change to a step file, and the reason the store gives.
type Case = (&'static str, fn(&mut Vec<u8>), &'static str);

#[test]
fn a_file_that_is_not_a_step_of_this_store_is_refused() {
    let cases: [Case; 4] = [
        ("magic", |bytes| bytes[0] = b'x', "it is not a file of this store"),
        (
            "format-0",
            |bytes| bytes[4..6].copy_from_slice(&[0, 0]),
            "it names no format",
        ),
        ("no-opening", |bytes| reframe(bytes, 7), "it names no step"),
        ("no-counter", |bytes| reframe(bytes, 15), "it names no step"),
    ];
    for (name, change, reason) in cases {
        let folder = Folder::new(name);
        two_steps(&folder);
        change_second_step(&folder, change);
        assert_eq!(corrupt_reason(&folder), reason, "{name}");
    }
}

/// Cuts the body of a framed file to `length` bytes, and says so in its header.
fn reframe(bytes: &mut Vec<u8>, length: u64) {
    bytes.truncate(14 + usize::try_from(length).unwrap());
    bytes[6..14].copy_from_slice(&length.to_le_bytes());
}

#[test]
fn a_gap_among_the_steps_or_a_strange_file_is_refused() {
    let folder = Folder::new("gap");
    two_steps(&folder);
    std::fs::remove_file(folder.step_file(1)).unwrap();
    assert_eq!(corrupt_reason(&folder), "a step is missing among the numbered steps");
    let folder = Folder::new("strange");
    two_steps(&folder);
    std::fs::write(folder.0.join("steps").join("notes"), b"").unwrap();
    let error = open_error(&folder);
    assert!(
        error.to_string().contains("notes: it is not a step file of this store"),
        "{error}"
    );
}

#[test]
fn a_folder_that_cannot_be_made_or_read_fails_cleanly() {
    let folder = Folder::new("unreadable");
    std::fs::create_dir_all(&folder.0).unwrap();
    std::fs::write(folder.0.join("steps"), b"").unwrap();
    assert!(matches!(open_error(&folder), Error::Io { .. }));
    let folder = Folder::new("unreadable-step");
    two_steps(&folder);
    std::fs::remove_file(folder.step_file(2)).unwrap();
    std::fs::create_dir(folder.step_file(2)).unwrap();
    let error = open_error(&folder);
    assert!(
        error
            .to_string()
            .starts_with(&folder.step_file(2).display().to_string()),
        "{error}"
    );
}

fn blob_file(folder: &Path, address: &BlobAddress) -> PathBuf {
    let name: String = address
        .0
        .iter()
        .flat_map(|byte| format!("{byte:02x}").into_bytes())
        .map(char::from)
        .collect();
    folder.join("blobs").join(name)
}

#[test]
fn a_blob_cut_short_or_unreadable_is_found() {
    let folder = Folder::new("blob");
    let mut store = PlainFileStore::open(&folder.0).unwrap();
    let address = BlobAddress([0x3c; 32]);
    store.put_blob(address, b"picture").unwrap();
    let path = blob_file(&folder.0, &address);
    let bytes = std::fs::read(&path).unwrap();
    std::fs::write(&path, &bytes[..bytes.len() - 1]).unwrap();
    assert!(matches!(store.blob(&address), Err(Error::Torn { .. })));
    let unreadable = BlobAddress([0x3d; 32]);
    std::fs::create_dir(blob_file(&folder.0, &unreadable)).unwrap();
    assert!(matches!(store.blob(&unreadable), Err(Error::Io { .. })));
}

#[path = "../../claudia-core/tests/convergence/harness.rs"]
mod harness;

/// Every replica keeps its steps in a folder of its own; opened again, it opens its folder anew.
struct InFolders(Folder);

impl harness::Stores for InFolders {
    type Store = PlainFileStore;

    fn empty(&mut self, replica: usize) -> PlainFileStore {
        PlainFileStore::open(self.0.0.join(replica.to_string())).unwrap()
    }

    fn reopen(&mut self, replica: usize, _store: &PlainFileStore) -> PlainFileStore {
        PlainFileStore::open(self.0.0.join(replica.to_string())).unwrap()
    }
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(16))]

    /// The convergence harness of the kernel, smaller, with every replica in its own folder: each, opened again from
    /// the files, is identical to the others.
    #[test]
    fn replicas_kept_in_folders_converge_and_open_identical(scenario in harness::scenario(0..20, false)) {
        let mut stores = InFolders(Folder::new("convergence"));
        let mut played = harness::play(&scenario, &mut stores);
        harness::assert_converged(&mut played, &mut stores)?;
    }
}

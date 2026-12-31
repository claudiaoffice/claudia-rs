//! The store of one file of JSON Lines (D3087), its saved session beside it (D3088): what every store does, what it
//! keeps across opening, and how it meets a crash, damage, or a file that is newer or not its own.
#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

#[path = "json_lines_store/compaction.rs"]
mod compaction;
#[path = "json_lines_store/crashes.rs"]
mod crashes;
#[path = "json_lines_store/one_file.rs"]
mod one_file;
#[path = "json_lines_store/people.rs"]
mod people;
#[path = "json_lines_store/reading.rs"]
mod reading;
#[path = "json_lines_store/session.rs"]
mod session;

use std::path::PathBuf;

use claudia_core::replication::{
    AllowAll, AuthorId, Dot, Key, OpeningId, Primitive, Primitives, Replica, Sequence, VersionVector,
};
use claudia_core::storage::{BlobAddress, MemoryStore, SealedLock, SealedOpening, SealedStep, Store, TakeBack};
use claudia_document_file::JsonLinesStore;

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
const AUTHOR: AuthorId = AuthorId(7);

/// A folder of its own for one test, deleted when the test ends: the document's file and the saved session go in it.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir()
            .join("claudia-document-file-tests")
            .join(format!("{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    fn file(&self) -> PathBuf {
        self.0.join("document.jsonl")
    }

    fn session(&self) -> PathBuf {
        self.0.join("session")
    }

    /// The store in the file, which is made if it is missing.
    fn open(&self) -> JsonLinesStore {
        made_if_missing(&self.file());
        JsonLinesStore::open(self.file(), self.session()).unwrap()
    }
}

/// Makes the document's file `file`, and its folder, where they are missing.
fn made_if_missing(file: &std::path::Path) {
    if !file.exists() {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        JsonLinesStore::make(file, dot(ANA, 1)).unwrap();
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

fn lock(opening: OpeningId, counter: u64) -> SealedLock {
    SealedLock {
        id: dot(opening, counter),
        bytes: vec![3, u8::from(counter == 2)],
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
    // An entry pruned is forgotten, and one with its id appended after the prune is kept.
    store.append_lock(lock(ANA, 1)).unwrap();
    store.prune_locks(&[dot(BEN, 1)], b"floor 2").unwrap();
    assert_eq!(store.locks().unwrap(), [lock(ANA, 2), lock(BEN, 2), lock(ANA, 1)]);
    assert_eq!(store.lock_floor().unwrap(), Some(b"floor 2".to_vec()));
    assert_eq!(store.session().unwrap(), None);
    store.save_session(b"one").unwrap();
    store.save_session(b"two").unwrap();
    assert_eq!(store.session().unwrap(), Some(b"two".to_vec()));
    store.clear_session().unwrap();
    store.clear_session().unwrap();
    assert_eq!(store.session().unwrap(), None);
    store.save_session(b"left").unwrap();
}

fn record(id: OpeningId) -> SealedOpening {
    SealedOpening {
        id,
        bytes: id.to_bytes().to_vec(),
    }
}

/// Only the first `steps` steps and `locks` lock entries of `opening` stay.
fn only(opening: OpeningId, steps: Option<usize>, locks: Option<usize>) -> TakeBack {
    TakeBack {
        opening,
        record: false,
        steps,
        locks,
    }
}

/// Who opened the document, and what an opening made being forgotten from some counter on, after which others have its ids (D3274).
fn takes_back_what_an_opening_made<S: Store>(store: &mut S)
where
    S::Error: std::fmt::Debug,
{
    for opening in [ANA, BEN] {
        store.add_opening(record(opening)).unwrap();
        for counter in 1..=3 {
            store.append(sealed(opening, counter)).unwrap();
            store.append_lock(lock(opening, counter)).unwrap();
        }
    }
    let all = VersionVector::default();
    let steps = |store: &S| -> Vec<Dot> { store.missing_from(&all).unwrap().iter().map(|step| step.id).collect() };
    let locks = |store: &S| -> Vec<Dot> { store.locks().unwrap().iter().map(|entry| entry.id).collect() };
    let bens = [1, 2, 3].map(|counter| dot(BEN, counter));
    store.take_back(&only(ANA, Some(1), None)).unwrap();
    assert_eq!(steps(store), [&[dot(ANA, 1)], &bens[..]].concat());
    assert_eq!((locks(store).len(), store.step(dot(ANA, 2)).unwrap()), (6, None));
    assert_eq!(store.step(bens[1]).unwrap(), Some(sealed(BEN, 2)));
    store.take_back(&only(ANA, None, Some(0))).unwrap();
    assert_eq!((locks(store), steps(store).len()), (bens.to_vec(), 4));
    let again = SealedStep {
        id: dot(ANA, 2),
        bytes: b"again".to_vec(),
    };
    store.append(again.clone()).unwrap();
    store.append_lock(lock(ANA, 1)).unwrap();
    assert_eq!(store.step(again.id).unwrap(), Some(again));
    let record_too = TakeBack {
        record: true,
        ..only(ANA, None, None)
    };
    store.take_back(&record_too).unwrap();
    assert_eq!(store.openings().unwrap(), [record(BEN)]);
    store.add_opening(record(ANA)).unwrap();
    assert_eq!(store.openings().unwrap(), [record(BEN), record(ANA)]);
    assert_eq!(store.opening(ANA).unwrap(), Some(record(ANA)));
    assert_eq!(store.opening(OpeningId::from_random(1)).unwrap(), None);
}

#[test]
fn what_was_taken_back_stays_forgotten_when_the_file_is_opened_again_and_compacted() {
    takes_back_what_an_opening_made(&mut MemoryStore::default());
    let folder = Folder::new("taken-back");
    let mut store = folder.open();
    takes_back_what_an_opening_made(&mut store);
    store
        .append(SealedStep {
            id: dot(BEN, 4),
            bytes: vec![7; 1_200_000],
        })
        .unwrap();
    store.take_back(&only(BEN, Some(3), None)).unwrap();
    let of = |store: &JsonLinesStore| {
        let steps = store.missing_from(&VersionVector::default()).unwrap();
        (steps, store.locks().unwrap(), store.openings().unwrap())
    };
    let before = of(&store);
    assert_eq!((before.0.len(), before.1.len(), before.2.len()), (5, 4, 2));
    let read = claudia_document_file::read(&folder.file()).unwrap();
    assert_eq!(read.missing_from(&VersionVector::default()).unwrap(), before.0);
    assert_eq!(read.openings().unwrap(), before.2);
    drop(store);
    let store = folder.open();
    assert!(std::fs::metadata(folder.file()).unwrap().len() < 5_000, "compacted");
    assert_eq!(of(&store), before);
}

#[test]
fn the_record_of_an_opening_is_written_once() {
    let folder = Folder::new("opening-twice");
    let mut store = folder.open();
    store.add_opening(record(ANA)).unwrap();
    let before = std::fs::read(folder.file()).unwrap();
    assert!(store.add_opening(record(ANA)).is_err());
    assert_eq!(std::fs::read(folder.file()).unwrap(), before);
}

#[test]
fn the_store_in_memory_behaves_as_a_store() {
    behaves_as_a_store(MemoryStore::default());
}

#[test]
fn the_store_in_one_file_behaves_as_a_store() {
    let folder = Folder::new("behaves");
    behaves_as_a_store(folder.open());
}

#[test]
fn the_store_in_one_file_keeps_everything_when_opened_again() {
    let folder = Folder::new("again");
    behaves_as_a_store(folder.open());
    let store = folder.open();
    assert_eq!(store.missing_from(&VersionVector::default()).unwrap().len(), 4);
    assert_eq!(store.step(dot(ANA, 2)).unwrap(), Some(sealed(ANA, 2)));
    assert_eq!(store.blob(&BlobAddress([0xa5; 32])).unwrap(), Some(b"picture".to_vec()));
    assert_eq!(store.locks().unwrap(), [lock(ANA, 2), lock(BEN, 2), lock(ANA, 1)]);
    assert_eq!(store.lock_floor().unwrap(), Some(b"floor 2".to_vec()));
    assert_eq!(store.session().unwrap(), Some(b"left".to_vec()));
}

/// The saved session is a file beside the document's, never a line of it (D3088): the document's file alone, opened
/// with another session file, carries none.
#[test]
fn the_saved_session_is_kept_beside_the_file_not_in_it() {
    let folder = Folder::new("beside");
    let mut store = folder.open();
    store.save_session(b"unfinished typing").unwrap();
    drop(store);
    assert!(folder.session().exists());
    let elsewhere = JsonLinesStore::open(folder.file(), folder.0.join("other-session")).unwrap();
    assert_eq!(elsewhere.session().unwrap(), None);
    drop(elsewhere);
    assert_eq!(folder.open().session().unwrap(), Some(b"unfinished typing".to_vec()));
}

fn typing(after: Option<Dot>, text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("text"),
        after,
        text: text.to_owned(),
    }])
}

fn words(replica: &Replica<JsonLinesStore>) -> String {
    replica
        .content()
        .text(&Key::of_document("text"))
        .map_or_else(String::new, Sequence::text)
}

#[test]
fn a_replica_opened_from_its_file_is_the_one_that_was_stored() {
    let folder = Folder::new("replica");
    let mut ana = Replica::new(ANA);
    let creating = ana.create(AUTHOR, 0, Primitives::default(), &AllowAll).unwrap().clone();
    let hello = ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap().clone();
    let mut ben = Replica::open(BEN, folder.open(), &AllowAll).unwrap();
    ben.receive(creating, &AllowAll).unwrap();
    ben.receive(hello, &AllowAll).unwrap();
    ben.make(AUTHOR, 0, typing(Some(dot(ANA, 6)), "!"), &AllowAll).unwrap();
    let content = ben.content().clone();
    drop(ben);
    let mut ben = Replica::open(BEN, folder.open(), &AllowAll).unwrap();
    assert_eq!(words(&ben), "hello!");
    assert_eq!(ben.content(), &content);
    assert_eq!(
        ben.make(AUTHOR, 0, Primitives::default(), &AllowAll).unwrap().id,
        dot(BEN, 2)
    );
}

#[path = "../../claudia-core/tests/convergence/harness.rs"]
mod harness;

/// Every replica keeps its steps in a file of its own. Opened again while its store is still open, which locks the file,
/// it opens what is on the disk under another name: the file and the session, copied as they are.
struct InFiles {
    folder: Folder,
    /// How many files there are.
    files: usize,
    /// The file each replica writes to since it was opened last.
    current: std::collections::BTreeMap<usize, String>,
}

impl InFiles {
    fn open(&self, name: &str) -> JsonLinesStore {
        made_if_missing(&self.file(name));
        JsonLinesStore::open(self.file(name), self.session(name)).unwrap()
    }

    fn file(&self, name: &str) -> std::path::PathBuf {
        self.folder.0.join(format!("{name}.jsonl"))
    }

    fn session(&self, name: &str) -> std::path::PathBuf {
        self.folder.0.join(format!("{name}.session"))
    }
}

impl harness::Stores for InFiles {
    type Store = JsonLinesStore;

    fn empty(&mut self, replica: usize) -> JsonLinesStore {
        self.open(&replica.to_string())
    }

    fn reopen(&mut self, replica: usize, _store: &JsonLinesStore) -> JsonLinesStore {
        self.files += 1;
        let again = format!("{replica}-again-{}", self.files);
        let before = self.current.insert(replica, again.clone());
        let name = before.unwrap_or_else(|| replica.to_string());
        std::fs::copy(self.file(&name), self.file(&again)).unwrap();
        if self.session(&name).exists() {
            std::fs::copy(self.session(&name), self.session(&again)).unwrap();
        }
        self.open(&again)
    }
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(16))]

    /// The convergence harness of the kernel, smaller, with every replica in a file of its own: each, opened again from
    /// its file, is identical to the others.
    #[test]
    fn replicas_kept_in_files_converge_and_open_identical(scenario in harness::scenario(0..20, false)) {
        let mut stores = InFiles {
            folder: Folder::new("convergence"),
            files: 0,
            current: std::collections::BTreeMap::new(),
        };
        let mut played = harness::play(&scenario, &mut stores);
        harness::assert_converged(&mut played, &mut stores)?;
    }
}

//! A document's file after a crash at any place, and after somebody changed anything in it (D3274): it shows only what was written, and all of it
//! once it came again from another device.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod claudia_file;
mod sealed_document;
mod signed_in;

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use claudia_core::replication::{AllowAll, Branch, DotRange, Key, Primitive, Primitives, Replica, VersionVector};
use claudia_core::storage::{Keeper, MemoryStore, Store, TakenBack};
use claudia_document_file::JsonLinesStore;
use claudia_server::host::Sealing;
use claudia_server::program::DocumentId;
use proptest::prelude::*;
use sealed_document::{DEVICE, NewDocument, nothing_but_a_paragraph, read};

/// A folder of its own, deleted at the end.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NUMBER: AtomicUsize = AtomicUsize::new(0);
        let name = format!("{}-{}", std::process::id(), NUMBER.fetch_add(1, Ordering::Relaxed));
        let path = std::env::temp_dir().join("claudia-changed-file").join(name);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    /// The store in a file that holds `bytes`.
    fn holding(&self, bytes: &[u8]) -> Result<JsonLinesStore, claudia_document_file::Error> {
        std::fs::write(self.file(), bytes).unwrap();
        self.open()
    }

    fn open(&self) -> Result<JsonLinesStore, claudia_document_file::Error> {
        JsonLinesStore::open(self.file(), self.0.join("session"))
    }

    fn file(&self) -> PathBuf {
        self.0.join("Letter.claudia")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A document in which Ana typed, claimed and let go: its id, the bytes of its file, and all it holds.
fn written() -> (DocumentId, Vec<u8>, Replica<JsonLinesStore>, Folder) {
    let folder = Folder::new();
    let new = NewDocument::draw();
    let mut replica = new.make(&folder.0, nothing_but_a_paragraph());
    let ana = new.author();
    for text in ["one", "two", "three"] {
        let typing = Primitives(vec![Primitive::Insert {
            sequence: Key::of_document("body"),
            after: None,
            text: text.to_owned(),
        }]);
        let step = replica.make(ana, 0, typing, &AllowAll).unwrap().id;
        let holds = vec![DotRange::of(step)];
        let claim = replica.claim(ana, 0, &Branch::Main, holds).unwrap().id;
        replica.release(ana, 0, claim).unwrap();
    }
    let file = folder.0.join("Claudia").join(format!("{}.claudia", new.id));
    (new.id, std::fs::read(file).unwrap(), replica, folder)
}

fn keeper<S: Store<Error: std::fmt::Debug>>(id: DocumentId, store: S) -> (Keeper<S>, Vec<TakenBack>) {
    Keeper::open_checked(store, Sealing::new(id.creating_step(), DEVICE).checks()).unwrap()
}

/// `keeper` gets all that `whole` has, as from another device.
fn gets_all(keeper: &mut Keeper<JsonLinesStore>, whole: &JsonLinesStore) {
    for record in whole.openings().unwrap() {
        keeper.keep_opening(record).unwrap();
    }
    for step in whole.missing_from(&VersionVector::default()).unwrap() {
        let envelope = keeper.read_step(&step).unwrap();
        keeper.keep_step(envelope, step).unwrap();
    }
    for entry in whole.locks().unwrap() {
        let envelope = keeper.read_lock(&entry).unwrap();
        keeper.keep_lock(envelope, entry).unwrap();
    }
}

/// Where a crash can leave the file: after each line from the `first` on, and within each, near its start and before its last byte.
fn cuts(bytes: &[u8], first: usize) -> Vec<usize> {
    let ends = bytes.iter().enumerate().filter(|(_, byte)| **byte == b'\n');
    let ends: Vec<usize> = ends.map(|(at, _)| at + 1).collect();
    let lines = ends.windows(2).skip(first);
    lines.flat_map(|line| [line[0], line[0] + 5, line[1] - 1]).collect()
}

/// Must not break: E18.9. The key risk of a record that goes right before the first thing its opening made: a crash in between leaves a document
/// that doesn't open, or takes back what is sound.
#[test]
fn must_not_break_a_crash_at_any_place_leaves_what_was_written_before_it() {
    let (id, bytes, whole, _folder) = written();
    for cut in cuts(&bytes, 0) {
        let folder = Folder::new();
        let (mut kept, taken_back) = keeper(id, folder.holding(&bytes[..cut]).unwrap());
        assert_eq!(taken_back, [], "at {cut}");
        gets_all(&mut kept, whole.store());
        drop(kept);
        let (_, taken_back) = keeper(id, folder.open().unwrap());
        assert_eq!(taken_back, [], "at {cut}");
        assert_eq!(read(id, folder.open().unwrap()).content(), whole.content(), "at {cut}");
    }
}

/// The byte at `at` of the line `number` of `bytes`, before its CRC, is another by `change`, and the CRC is right again, as somebody makes it who
/// knows the format.
fn changed(bytes: &[u8], number: prop::sample::Index, at: prop::sample::Index, change: u8) -> Vec<u8> {
    let mut lines: Vec<Vec<u8>> = bytes
        .split_inclusive(|&byte| byte == b'\n')
        .map(<[u8]>::to_vec)
        .collect();
    let number = 1 + number.index(lines.len() - 1);
    let line = &mut lines[number];
    // `,"crc":"` and eight digits, `"}` and the line feed.
    let end = line.len() - 19;
    assert_eq!(line[end..end + 8], *b",\"crc\":\"");
    line[at.index(end)] ^= change;
    let crc = format!("{:08x}", crc32c(&line[..end]));
    line[end + 8..end + 16].copy_from_slice(crc.as_bytes());
    lines.concat()
}

fn crc32c(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |crc, _| {
            crc >> 1 ^ if crc & 1 == 1 { 0x82f6_3b78 } else { 0 }
        })
    })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: ProptestConfig::default().cases / 2, ..ProptestConfig::default() })]

    /// Must not break: E18.9. The key risk of a file somebody changes, also where it says what a line is, whose it is and its number: it shows what
    /// nobody wrote, or never gets back what was. A file with a line that is none is refused, and left as it is.
    #[test]
    fn must_not_break_whatever_is_changed_in_a_file_it_shows_only_what_was_written(
        number in any::<prop::sample::Index>(), at in any::<prop::sample::Index>(), change in 1..=127_u8,
    ) {
        let (id, bytes, whole, _folder) = written();
        let folder = Folder::new();
        let bytes = changed(&bytes, number, at, change);
        let Ok(store) = folder.holding(&bytes) else {
            prop_assert_eq!(std::fs::read(folder.file()).unwrap(), bytes);
            return Ok(());
        };
        let (mut kept, taken_back) = keeper(id, store);
        // Read by a copy in memory, which leaves the file alone.
        let mut copy = MemoryStore::default();
        for record in kept.store().openings().unwrap() {
            let _ = copy.add_opening(record);
        }
        for step in kept.store().missing_from(&VersionVector::default()).unwrap() {
            let _ = copy.append(step);
        }
        for entry in kept.store().locks().unwrap() {
            let _ = copy.append_lock(entry);
        }
        let shown = read(id, copy);
        for step in shown.history().steps() {
            prop_assert!(whole.history().steps().contains(step));
        }
        for entry in shown.lock_entries() {
            prop_assert!(whole.lock_entries().contains(&entry));
        }
        kept.take_back(&taken_back).unwrap();
        gets_all(&mut kept, whole.store());
        drop(kept);
        let (_, taken_back) = keeper(id, folder.open().unwrap());
        prop_assert_eq!(taken_back, []);
        let again = read(id, folder.open().unwrap());
        prop_assert_eq!(again.content(), whole.content());
        prop_assert_eq!(again.lock_entries(), whole.lock_entries());
    }
}

/// Must not break: E18.9. A crash as what was changed is taken back: it is found again as the document is opened next.
#[test]
fn must_not_break_a_crash_while_taking_back_loses_nothing_more() {
    let (id, bytes, whole, _folder) = written();
    let text = String::from_utf8(bytes.clone()).unwrap();
    let second_step = text
        .lines()
        .enumerate()
        .filter(|(_, line)| line.starts_with("{\"t\":\"step\""))
        .nth(1);
    let (number, line) = second_step.unwrap();
    // Within what it holds.
    let at = line.find("\"b\":\"").unwrap() + 90;
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let other = if line.as_bytes()[at] == b'A' { "B" } else { "A" };
    lines[number].replace_range(at..=at, other);
    let end = lines[number].rfind(",\"crc\"").unwrap();
    let crc = crc32c(&lines[number].as_bytes()[..end]);
    lines[number].replace_range(end.., &format!(",\"crc\":\"{crc:08x}\"}}"));
    let changed = lines.join("\n") + "\n";

    let folder = Folder::new();
    let (mut kept, taken_back) = keeper(id, folder.holding(changed.as_bytes()).unwrap());
    assert_eq!((taken_back.len(), kept.number_kept()), (1, 1));
    kept.take_back(&taken_back).unwrap();
    drop(kept);
    let after = std::fs::read(folder.file()).unwrap();
    assert!(after.starts_with(changed.as_bytes()), "what is changed is still there");
    for cut in changed.len()..=after.len() {
        let folder = Folder::new();
        let (mut kept, taken_back) = keeper(id, folder.holding(&after[..cut]).unwrap());
        assert_eq!(
            (taken_back.is_empty(), kept.number_kept()),
            (cut == after.len(), 1),
            "at {cut}"
        );
        kept.take_back(&taken_back).unwrap();
        gets_all(&mut kept, whole.store());
        drop(kept);
        assert_eq!(read(id, folder.open().unwrap()).content(), whole.content(), "at {cut}");
    }
}

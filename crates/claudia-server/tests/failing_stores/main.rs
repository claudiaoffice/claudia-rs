//! The document host over a store that fails or panics (D3081, D3090, D3091, Taiga #1043), by what fails: opening,
//! closing, windows, steps, panics and creating. Its core is tested without a runtime (the opening sequence and the
//! list of openings not closed cleanly, attaching and detaching windows, what goes to which window when steps come);
//! whole document hosts with one, where a panic stays in its document.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use claudia_core::replication::{AllowAll, Dot, Key, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica};
use claudia_core::storage::{MemoryStore, SealedStep, Store};
use claudia_server::host::{DocumentHost, HostNow, ShownTextOperation, WindowEvent, WindowId};
use claudia_server::program::{DataFolder, DocumentFolder, DocumentId, Settings};
use empty_document::claudia_file;
use failing_store::{FailingStore, kept};

#[path = "../empty_document/mod.rs"]
mod empty_document;
#[path = "../failing_store/mod.rs"]
mod failing_store;
#[path = "../new_document/mod.rs"]
mod new_document;
#[path = "../sealed_document/mod.rs"]
mod sealed_document;
#[path = "../signed_in/mod.rs"]
mod signed_in;

mod closing;
mod creating;
mod locked;
mod meeting;
mod opening;
mod panics;
mod steps;
mod windows;

/// The time the document host is told: none of these tests waits for one.
const NOW: HostNow = HostNow { wall_seconds: 0 };
/// Longer than any answer takes here, so that a wait this long never ends for the time.
const LONG: std::time::Duration = std::time::Duration::from_secs(30);
/// The document "letter": named by the creating step another device makes in these tests, its opening 77 (D3110).
const LETTER: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x4d),
    counter: 1,
});
/// The document "memo", which is empty: named by an id no creating step here makes (D3110).
const MEMO: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0xe0),
    counter: 1,
});
/// The document "slow", which is empty (D3110).
const SLOW: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x510),
    counter: 1,
});

/// A folder of its own for one test, deleted when the test ends.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir()
            .join("claudia-server-tests")
            .join(format!("{}-core-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    fn folder(&self) -> DocumentFolder {
        DocumentFolder::open(&self.0, self.0.join("Letter.claudia")).unwrap()
    }

    /// The openings not closed cleanly, as the folder's file lists them now.
    fn listed(&self) -> Vec<OpeningId> {
        self.folder().not_closed_cleanly()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn typing(text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: text.to_owned(),
    }])
}

/// Steps another device made in LETTER, as [`steps_in`] has them.
fn steps_of_a_peer(texts: &[&str]) -> Vec<SealedStep> {
    steps_in(LETTER, texts)
}

/// Steps another device made in `document`, sealed as they come over a connection: the creating step, which puts in a
/// paragraph break and "c", then one step for each of `texts`, at the head of the text, so in its first paragraph (D3073).
fn steps_in(document: DocumentId, texts: &[&str]) -> Vec<SealedStep> {
    let mut peer = Replica::new(document.creating_step().opening);
    let author = signed_in::founding_author(document);
    let first = format!("{PARAGRAPH_BREAK}c");
    let mut steps = vec![peer.create(author, 0, typing(&first), &AllowAll).unwrap().clone()];
    for text in texts {
        steps.push(peer.make(author, 0, typing(text), &AllowAll).unwrap().clone());
    }
    steps.iter().map(SealedStep::seal).collect()
}

/// Whether `event` is a text event of another device's change that puts in the characters of `text`, in any order,
/// and deletes nothing; paragraph breaks are not counted.
fn shows(event: Option<&WindowEvent>, text: &str) -> bool {
    let Some(WindowEvent::Text {
        cause: None,
        operations,
    }) = event
    else {
        return false;
    };
    let mut put_in: Vec<char> = Vec::new();
    for operation in operations {
        match operation {
            ShownTextOperation::Insert { chunk, .. } => put_in.extend(chunk.text.chars()),
            ShownTextOperation::ParagraphBreak { .. } => {}
            ShownTextOperation::Delete { .. } => return false,
        }
    }
    let mut wanted: Vec<char> = text.chars().collect();
    put_in.sort_unstable();
    wanted.sort_unstable();
    put_in == wanted
}

/// What goes to which window when `step` comes from another device; nothing when it is refused.
/// Whether `event` gives one step its line in the history.
fn lists_a_step(event: Option<&WindowEvent>) -> bool {
    matches!(event, Some(WindowEvent::StepsListed { cause: None, lines, .. }) if lines.len() == 1)
}

fn received(host: &mut DocumentHost<FailingStore>, step: &SealedStep) -> Vec<(WindowId, WindowEvent)> {
    host.receive(None, step, NOW).unwrap_or_default().windows
}

fn opened(scratch: &Scratch, store: FailingStore) -> DocumentHost<FailingStore> {
    let mut host = DocumentHost::open(scratch.folder(), &Settings::default(), |_| Ok(store)).unwrap();
    let people = signed_in::founders_people(LETTER).unwrap();
    host.unlock(signed_in::founding_author(LETTER), people, NOW).unwrap();
    host
}

/// `store`, which holds the people of the document in `folder` and its creating step: what a person can sign in to. What it
/// counts begins after them.
fn with_a_document(folder: &DocumentFolder, set: impl FnOnce(&mut FailingStore)) -> FailingStore {
    let file = folder.file();
    let document: DocumentId = file.file_stem().and_then(|id| id.to_str()).unwrap().parse().unwrap();
    let mut held = MemoryStore::default();
    signed_in::add_people(&mut held, document);
    kept(held.append(steps_in(document, &[]).remove(0)));
    let mut store = FailingStore::holding(held);
    set(&mut store);
    store
}

/// A data folder of the test's own, which holds the documents LETTER and MEMO.
fn data_with_documents(scratch: &Scratch) -> DataFolder {
    let data = scratch.0.join("data");
    empty_document::make(&data, LETTER);
    empty_document::make(&data, MEMO);
    DataFolder::lock(data).unwrap()
}

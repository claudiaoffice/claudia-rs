//! The documents the end-to-end tests seed their devices with, in `tests/fixtures/documents/` (Taiga #1049): made
//! here through the kernel and the store the program uses, so that each committed file is what this build writes. A
//! change to the file's format makes this test fail; `CLAUDIA_WRITE_SEEDS=1` writes them anew.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod common;

use std::path::{Path, PathBuf};

use claudia_core::replication::{
    AllowAll, AuthorId, Dot, DotRange, Key, OpeningId, Primitive, Primitives, Replica, Value,
};
use claudia_document_file::JsonLinesStore;
use common::Scratch;

/// Where the seed documents are, each a folder with its file.
fn seeds() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/documents")
}

/// Who writes the seed documents.
const ANA: AuthorId = AuthorId(0x0a7a);

/// Ana's document in the folder `folder`, in which she typed "Hello, world" as she created it.
fn create_greeting(folder: &Path) -> Replica<JsonLinesStore> {
    std::fs::create_dir_all(folder).unwrap();
    let creating = Dot {
        opening: OpeningId::from_random(0x0a7a),
        counter: 1,
    };
    JsonLinesStore::make(&folder.join("document.jsonl"), creating).unwrap();
    let store = JsonLinesStore::open(folder.join("document.jsonl"), folder.join("session")).unwrap();
    let mut ana = Replica::open(OpeningId::from_random(0x0a7a), store, &AllowAll).unwrap();
    let typing = Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: "Hello, world".into(),
    }]);
    ana.create(ANA, 0, typing, &AllowAll).unwrap();
    ana
}

/// `greeting`: Ana typed "Hello, world", deleted the comma and set the title, so that its main shows a text with a
/// character deleted, and a register. A data folder keeps it under its id, its creating step's dot,
/// `00000000000000000000000000000a7a-1` (D3110).
fn write_greeting(folder: &Path) {
    let mut ana = create_greeting(folder);
    let mut comma = ana.history().steps()[0].id;
    comma.counter += 5;
    let edits = Primitives(vec![
        Primitive::Delete {
            sequence: Key::of_document("body"),
            ranges: vec![DotRange::of(comma)],
        },
        Primitive::Set {
            register: Key::of_document("title"),
            value: Some(Value::Text("Greeting".into())),
            replaces: Vec::new(),
        },
    ]);
    ana.make(ANA, 1, edits, &AllowAll).unwrap();
}

/// `beginning`: the same document with its creating step only, as a device has it that got a copy before Ana went on: the
/// rest comes from another device (Taiga #1059).
fn write_beginning(folder: &Path) {
    create_greeting(folder);
}

/// What writes one seed document into the folder it is given.
type Writer = fn(&Path);

#[test]
fn the_seed_documents_are_what_this_build_writes() {
    let writers: [(&str, Writer); 2] = [("greeting", write_greeting), ("beginning", write_beginning)];
    for (name, write) in writers {
        let scratch = Scratch::new(&format!("seeds-{name}"));
        write(scratch.path());
        let made = std::fs::read(scratch.path().join("document.jsonl")).unwrap();
        let committed = seeds().join(name).join("document.jsonl");
        if std::env::var("CLAUDIA_WRITE_SEEDS").is_ok_and(|value| value == "1") {
            std::fs::create_dir_all(committed.parent().unwrap()).unwrap();
            std::fs::write(&committed, &made).unwrap();
        }
        let kept = std::fs::read(&committed).unwrap_or_default();
        assert!(
            kept == made,
            "{} is not what this build writes: run this test with CLAUDIA_WRITE_SEEDS=1",
            committed.display()
        );
    }
}

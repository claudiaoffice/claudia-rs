//! The documents the end-to-end tests seed their devices with, in `tests/fixtures/documents/` (Taiga #1049): made
//! here through the kernel and the store the program uses, and sealed as the program seals them (D3274). As their keys and signatures are
//! random, each writing makes others: `CLAUDIA_WRITE_SEEDS=1` writes them anew, with the document's id beside them in `ID`. Otherwise this
//! checks that this build reads the committed ones as they were written: a change to the file's format makes it fail.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod claudia_file;
mod common;
mod sealed_document;
mod signed_in;

use std::path::{Path, PathBuf};

use claudia_core::replication::{AllowAll, DotRange, Key, Primitive, Primitives, Value};
use claudia_core::storage::{Keeper, Store};
use claudia_document_file::JsonLinesStore;
use claudia_server::host::Sealing;
use claudia_server::program::DocumentId;
use common::Scratch;
use sealed_document::{DEVICE, NewDocument, read};

/// Where the seed documents are, each a folder with its file.
fn seeds() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/documents")
}

fn file_of(seed: &str) -> PathBuf {
    seeds().join(seed).join("document.jsonl")
}

/// Writes `greeting`: Ana typed "Hello, world" as she created it, deleted the comma and set the title, so that its main shows a text with a
/// character deleted, and a register. And `beginning`: the same document with its creating step only, as a device has it that got a
/// copy before Ana went on: the rest comes from another device (Taiga #1059).
fn write_seeds() {
    let scratch = Scratch::new("seeds");
    std::fs::create_dir_all(scratch.path()).unwrap();
    let made = scratch.path().join("document.jsonl");
    let new = NewDocument::draw();
    JsonLinesStore::make(&made, new.id.creating_step()).unwrap();
    let store = JsonLinesStore::open(&made, scratch.path().join("session")).unwrap();
    let typing = Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: "Hello, world".into(),
    }]);
    let mut ana = new.make_in(store, typing);
    std::fs::copy(&made, file_of("beginning")).unwrap();
    let mut comma = new.id.creating_step();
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
    ana.make(new.author(), 1, edits, &AllowAll).unwrap();
    std::fs::copy(&made, file_of("greeting")).unwrap();
    std::fs::write(seeds().join("ID"), format!("{}\n", new.id)).unwrap();
}

#[test]
fn the_seed_documents_are_read_by_this_build_as_they_were_written() {
    if std::env::var("CLAUDIA_WRITE_SEEDS").is_ok_and(|value| value == "1") {
        write_seeds();
    }
    let id = std::fs::read_to_string(seeds().join("ID")).unwrap();
    let id: DocumentId = id.trim_end().parse().unwrap();
    for (seed, text, title) in [
        ("beginning", "Hello, world", None),
        ("greeting", "Hello world", Some("Greeting")),
    ] {
        let anew = "run this test with CLAUDIA_WRITE_SEEDS=1";
        assert_eq!(
            claudia_document_file::document_in(&file_of(seed)).unwrap(),
            Some(id.creating_step())
        );
        let store = claudia_document_file::read(&file_of(seed)).unwrap();
        let checks = Sealing::new(id.creating_step(), DEVICE).checks();
        let (_, taken_back) = Keeper::open_checked(store.clone(), checks).unwrap();
        assert_eq!(taken_back, [], "{seed}: {anew}");
        assert_ne!(store.people().unwrap().records, []);
        let replica = read(id, store);
        let shown = replica.content().text(&Key::of_document("body")).unwrap().text();
        assert_eq!(shown, text, "{seed}: {anew}");
        let register = Key::of_document("title");
        let title = title.map(|title: &str| Value::Text(title.to_owned()));
        assert_eq!(
            replica.content().registers().value(&register),
            title.as_ref(),
            "{seed}: {anew}"
        );
    }
}

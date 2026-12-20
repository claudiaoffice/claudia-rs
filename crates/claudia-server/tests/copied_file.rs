//! A document's file copied to another program's data folder: it opens there as the same document, under a new
//! opening id and the other program's author id, without the saved session (D3074, D3082, D3088, Taiga #1098).

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod common;

use claudia_core::replication::{AllowAll, Dot, Key, OpeningId, Primitive, Primitives, Replica, Sequence};
use claudia_core::storage::Store;
use claudia_document_file::JsonLinesStore;
use claudia_server::program::{DataFolder, DocumentFolder, DocumentId};
use common::Scratch;

/// The document "letter": named by the creating step another device makes in these tests, its opening 77 (D3110).
const LETTER: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x4d),
    counter: 1,
});

fn typing(text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("text"),
        after: None,
        text: text.to_owned(),
    }])
}

fn open(folder: &DocumentFolder) -> Replica<JsonLinesStore> {
    let store = JsonLinesStore::open(folder.file(), folder.session()).unwrap();
    Replica::open(folder.opening(), store, &AllowAll).unwrap()
}

fn words(replica: &Replica<JsonLinesStore>) -> String {
    replica
        .content()
        .text(&Key::of_document("text"))
        .map_or_else(String::new, Sequence::text)
}

/// Must not break: E18.2. The key risk of a document that travels as one file: a copied file opened under the
/// original's ids would give one id to two steps, and one that carried the saved session would publish another's
/// unfinished typing (D3074, D3088).
#[test]
fn must_not_break_a_copied_file_opens_under_a_new_opening_and_author_without_the_saved_session() {
    let scratch = Scratch::new("copied");
    let ana_data = DataFolder::lock(scratch.path().join("ana")).unwrap();
    let ana = ana_data.open_document(LETTER).unwrap();
    let mut replica = open(&ana);
    replica
        .create(ana.author(), 0, Primitives::default(), &AllowAll)
        .unwrap();
    replica.make(ana.author(), 0, typing("hello"), &AllowAll).unwrap();
    drop(replica);
    JsonLinesStore::open(ana.file(), ana.session())
        .unwrap()
        .save_session(b"unfinished typing")
        .unwrap();

    let ben_data = DataFolder::lock(scratch.path().join("ben")).unwrap();
    let ben_path = ben_data.open_document(LETTER).unwrap().file();
    std::fs::create_dir_all(ben_path.parent().unwrap()).unwrap();
    std::fs::copy(ana.file(), &ben_path).unwrap();
    let ben = ben_data.open_document(LETTER).unwrap();
    assert_ne!(ben.author(), ana.author());
    assert_ne!(ben.opening(), ana.opening());
    let mut replica = open(&ben);
    assert_eq!(words(&replica), "hello");
    let step = replica.make(ben.author(), 0, typing("dear "), &AllowAll).unwrap();
    assert_eq!(
        (step.id.opening, step.id.counter, step.author),
        (ben.opening(), 1, ben.author())
    );
    drop(replica);
    assert_eq!(
        JsonLinesStore::open(ben.file(), ben.session())
            .unwrap()
            .session()
            .unwrap(),
        None
    );
}

//! Signing in to a document (Taiga #1215, `doc/specs/e18-14/sharing.feature`): only its users get in, by their name and
//! password, one of them for each run of the program.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod claudia_file;
mod common;
mod new_document;
mod signed_in;

use claudia_core::people::Role;
use claudia_core::replication::{AllowAll, Dot, Key, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica};
use claudia_core::storage::{KeySlotHash, SealedEpochKeys, SealedKeySlot, SealedPeopleRecord, SealedRecordHash, Store};
use claudia_document_file::JsonLinesStore;
use claudia_encrypt::{PasswordCost, sha256};
use claudia_server::Error;
use claudia_server::documents::Documents;
use claudia_server::program::{DataFolder, DocumentId};
use claudia_server::sign_in::Founder;
use common::Scratch;
use new_document::new_document;
use signed_in::PASSWORD;

const THESIS: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(9),
    counter: 1,
});

fn started(scratch: &Scratch) -> Documents {
    let documents = Documents::new(DataFolder::lock(scratch.path()).unwrap());
    let documents = documents.with_password_cost(PasswordCost::cheap());
    documents.open_all().unwrap();
    documents
}

/// Puts what makes `founder` the owner of a document into `store`, as any device could send it.
fn add(store: &mut JsonLinesStore, founder: &Founder) {
    for bytes in founder.people.epoch_keys.clone() {
        let hash = claudia_server::sealed::hash_of_line(&bytes);
        store.add_epoch_keys(SealedEpochKeys { hash, bytes }).unwrap();
    }
    for bytes in founder.people.records.clone() {
        let hash = SealedRecordHash(sha256(&bytes));
        store.add_people_record(SealedPeopleRecord { hash, bytes }).unwrap();
    }
    for bytes in founder.people.key_slots.clone() {
        let hash = KeySlotHash(sha256(&bytes));
        store.add_key_slot(SealedKeySlot { hash, bytes }).unwrap();
    }
}

/// Puts [`THESIS`], which Ana made, into the data folder of `scratch`, with what `more` adds to its file.
fn anas_thesis(scratch: &Scratch, more: impl FnOnce(&mut JsonLinesStore)) {
    let mut store = claudia_file::open(scratch.path(), &THESIS.to_string()).unwrap();
    more(&mut store);
    let mut replica = Replica::open(OpeningId::from_random(9), store, &AllowAll).unwrap();
    let first_break = Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: PARAGRAPH_BREAK.to_string(),
    }]);
    let ana = signed_in::founding_author(THESIS);
    replica.create(ana, 0, first_break, &AllowAll).unwrap();
}

/// Must not break: E18.14. The key risk of signing in: somebody without her password opens Ana's document, or Ana can't.
#[tokio::test]
async fn must_not_break_a_document_opens_only_for_its_user_with_the_right_password() {
    let scratch = Scratch::new("open-as");
    let documents = started(&scratch);
    let window = documents.create(new_document("Ana", "Thesis")).await.unwrap();
    let id = window.document();
    assert_eq!(
        (window.welcome().author_name.as_str(), window.welcome().role),
        ("Ana", Role::Owner)
    );
    // Before and after she is signed in, a wrong name and a wrong password are said alike.
    for signed_in in [true, false] {
        for (name, password) in [("Ana", "thesis-2027"), ("Carla", PASSWORD), ("", ""), ("Ana", "")] {
            let refused = documents.open_as(id, name, password).await;
            assert!(
                matches!(refused, Err(Error::WrongNameOrPassword)),
                "{signed_in} {name}: {refused:?}"
            );
        }
        if signed_in {
            documents.open_as(id, " ana", PASSWORD).await.unwrap();
        }
    }
    documents.stop().await;
    drop((window, documents));
    let documents = started(&scratch);
    let refused = documents.open_as(id, "Ana", "Thesis-2028").await;
    assert!(matches!(refused, Err(Error::WrongNameOrPassword)), "{refused:?}");
    let window = documents.open_as(id, "Ana", PASSWORD).await.unwrap();
    assert_eq!(window.welcome().author_name, "Ana");
    documents.stop().await;
}

/// Anybody who is connected can add people records and key slots. Ben makes himself the owner by a first record of his own,
/// and a slot for it: it opens nothing.
#[tokio::test]
async fn must_not_break_nobody_founds_a_document_a_second_time() {
    let scratch = Scratch::new("open-as-founded-twice");
    let ben = Founder::of(THESIS, "Ben", PASSWORD, PasswordCost::cheap()).unwrap();
    anas_thesis(&scratch, |store| {
        add(store, &ben);
        signed_in::add_people(store, THESIS);
    });
    let documents = started(&scratch);
    let refused = documents.open_as(THESIS, "Ben", PASSWORD).await;
    assert!(matches!(refused, Err(Error::WrongNameOrPassword)), "{refused:?}");
    signed_in::window(&documents, THESIS).await.unwrap();
    documents.stop().await;
}

/// A first record made for another document founds nothing in this one, whoever made it.
#[tokio::test]
async fn the_people_of_another_document_are_not_this_ones() {
    let scratch = Scratch::new("open-as-other-document");
    let other = DocumentId::of_creating_step(Dot {
        opening: OpeningId::from_random(10),
        counter: 1,
    });
    let elsewhere = Founder::of(other, "Ana", PASSWORD, PasswordCost::cheap()).unwrap();
    anas_thesis(&scratch, |store| add(store, &elsewhere));
    let documents = started(&scratch);
    let refused = signed_in::window(&documents, THESIS).await;
    assert!(matches!(refused, Err(Error::WrongNameOrPassword)), "{refused:?}");
    documents.stop().await;
}

/// Its file may already be of today's format: that version kept a list of openings beside it as this one keeps none.
#[tokio::test]
async fn a_document_without_people_is_said_to_be_an_older_versions() {
    let scratch = Scratch::new("open-as-older");
    anas_thesis(&scratch, |_| {});
    let folder = scratch.path().join("documents").join(THESIS.to_string());
    std::fs::create_dir_all(&folder).unwrap();
    let list = "format = 1\nnot_closed_cleanly = [\"0000000000000009\"]\n";
    std::fs::write(folder.join("openings.toml"), list).unwrap();
    let documents = started(&scratch);
    let refused = signed_in::window(&documents, THESIS).await;
    assert!(matches!(refused, Err(Error::MadeByOlderVersion)), "{refused:?}");
    documents.stop().await;
}

/// Two windows that come at once, as when claudia was started again, both get in.
#[tokio::test]
async fn windows_that_sign_in_at_once_all_get_in() {
    let scratch = Scratch::new("open-as-at-once");
    anas_thesis(&scratch, |store| signed_in::add_people(store, THESIS));
    let documents = started(&scratch);
    let (one, other) = tokio::join!(
        signed_in::window(&documents, THESIS),
        signed_in::window(&documents, THESIS)
    );
    assert_ne!(one.unwrap().id(), other.unwrap().id());
    documents.stop().await;
}

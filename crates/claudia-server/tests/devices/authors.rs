//! The document every device of the tests has, and authors who write in a document without a device: sealed and signed as the program does
//! it (D3274). The records of their openings go wherever their steps go (`sealed_document::records_before`).

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use claudia_core::people::People;
use claudia_core::replication::{AllowAll, AuthorId, Dot, Key, OpeningId, Primitive, Primitives, Replica};
use claudia_core::storage::{Keeper, MemoryStore, SealedStep, Seals, Store};
use claudia_encrypt::{DocumentSalt, KeySlotTry, OpeningKey, SigningKeyPair, open_key_slot};
use claudia_server::host::Sealing;
use claudia_server::people_records;
use claudia_server::program::DocumentId;

use crate::sealed_document::{self, NewDocument, nothing_but_a_paragraph, records_before};
use crate::signed_in::PASSWORD;

/// The document every device has, and its creating step: the same for all devices of a run, as if copied.
static SHARED: LazyLock<(DocumentId, SealedStep)> = LazyLock::new(|| {
    let new = NewDocument::draw();
    let made = new.make_in(MemoryStore::default(), nothing_but_a_paragraph());
    let creating = made.store().step(new.id.creating_step()).unwrap().unwrap();
    let founder = crate::signed_in::founder(new.id).holder();
    let people = crate::signed_in::founders_people(new.id).unwrap();
    writers().insert(new.id.creating_step(), (founder.user, founder.signing, people));
    (new.id, creating)
});

/// Who created each document, by its creating step.
type Writers = HashMap<Dot, Writer>;

/// Somebody who writes: their id, what they sign with, and the people of the document.
type Writer = (AuthorId, Arc<SigningKeyPair>, People);

fn writers() -> std::sync::MutexGuard<'static, Writers> {
    static WRITERS: LazyLock<Mutex<Writers>> = LazyLock::new(Mutex::default);
    WRITERS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The document every device has, named by the dot of its creating step (D3161), which [`creating_step`] is.
pub(crate) fn document() -> DocumentId {
    SHARED.0
}

/// The creating step of [`document`], made by Ana, whom every device signs in: the first paragraph break of its text (D3111),
/// so that the steps typed at its head show in a window, in the first paragraph (D3073).
pub(crate) fn creating_step() -> SealedStep {
    SHARED.1.clone()
}

/// The creating step of the document `id`, which Ana made on a device, read from a copy of its `file`.
pub(crate) fn creating_step_of(id: DocumentId, file: &Path) -> SealedStep {
    let writer = writer(id, file, "Ana", PASSWORD);
    writers().insert(id.creating_step(), writer);
    let store = claudia_document_file::read(file).unwrap();
    store.step(id.creating_step()).unwrap().unwrap()
}

/// Who signs in to the document `id` in `file` as `name` with `password`.
fn writer(id: DocumentId, file: &Path, name: &str, password: &str) -> Writer {
    let store = claudia_document_file::read(file).unwrap();
    sealed_document::keep_records(&store);
    let kept = store.people().unwrap();
    let slots: Vec<Vec<u8>> = kept.key_slots.iter().map(|slot| slot.bytes.clone()).collect();
    let salt = DocumentSalt::of_document(id.to_string().as_bytes());
    let Ok(KeySlotTry::Opened { slots, .. }) = open_key_slot(&slots, salt, name, password) else {
        unreachable!("{name} signs in so");
    };
    let content = slots.into_iter().next().unwrap().1;
    let first = claudia_core::storage::PeopleRecordId(content.first_people_record);
    let people = people_records::people_of(first, &kept.records).unwrap();
    (AuthorId(content.user), Arc::new(content.signing), people)
}

/// Someone who writes on a device: a replica of the document of their own.
pub(crate) struct Author {
    document: Dot,
    key: Arc<OpeningKey>,
    who: Writer,
    replica: Replica,
}

impl Author {
    /// An author of [`document`], on one more device of Ana's.
    pub(crate) fn new() -> Self {
        Self::of(&creating_step())
    }

    /// An author of the document `creating` creates: who created it, as on one more device of
    /// theirs, since only a user's steps count.
    pub(crate) fn of(creating: &SealedStep) -> Self {
        let who = writers().get(&creating.id).unwrap().clone();
        Self::writing(creating, who)
    }

    /// Who signs in to [`document`] in `file` as `name` with `password`, on one more device.
    pub(crate) fn signed_in(file: &Path, name: &str, password: &str) -> Self {
        Self::writing(&creating_step(), writer(document(), file, name, password))
    }

    fn writing(creating: &SealedStep, who: Writer) -> Self {
        let key = Arc::new(OpeningKey::draw().unwrap());
        let checks = Sealing::new(creating.id, sealed_document::DEVICE).checks();
        let (mut keeper, _) = Keeper::open_checked(MemoryStore::default(), checks).unwrap();
        for record in records_before(std::slice::from_ref(creating)) {
            assert!(keeper.keep_opening(record).unwrap());
        }
        let envelope = keeper.read_step(creating).unwrap();
        keeper.keep_step(envelope, creating.clone()).unwrap();
        Self::unlocked(creating.id, key, who, keeper)
    }

    fn unlocked(document: Dot, key: Arc<OpeningKey>, who: Writer, keeper: Keeper<MemoryStore>) -> Self {
        let seals = seals(document, &key, &who, &keeper);
        let opening = OpeningId::from_bytes(key.id());
        Self {
            document,
            key,
            who,
            replica: Replica::unlock_sealed(opening, keeper, Some(seals), &AllowAll).unwrap(),
        }
    }

    /// This author, whose opening says that it is `user`'s, as only a changed claudia would.
    pub(crate) fn by(self, user: AuthorId) -> Self {
        let (_, signing, people) = self.who;
        Self::unlocked(
            self.document,
            self.key,
            (user, signing, people),
            self.replica.into_keeper(),
        )
    }

    fn make(&mut self, after: Option<Dot>, text: &str) -> SealedStep {
        let typing = Primitives(vec![Primitive::Insert {
            sequence: Key::of_document("body"),
            after,
            text: text.to_owned(),
        }]);
        let made = self.replica.make(self.who.0, 0, typing, &AllowAll).unwrap().id;
        sealed_document::keep_records(self.replica.store());
        self.replica.store().step(made).unwrap().unwrap()
    }

    /// `count` steps that each type `text`, sealed.
    pub(crate) fn types(&mut self, text: &str, count: usize) -> Vec<SealedStep> {
        (0..count).map(|_| self.make(None, text)).collect()
    }

    /// Takes in `steps`, as when the author has read them.
    pub(crate) fn receives(&mut self, steps: &[SealedStep]) {
        for record in records_before(steps) {
            self.replica.keeper_mut().keep_opening(record).unwrap();
        }
        // It is read with who opened what as of now.
        let checks = Sealing::new(self.document, sealed_document::DEVICE).checks();
        let (keeper, _) = Keeper::open_checked(self.replica.store().clone(), checks).unwrap();
        let (key, who) = (Arc::clone(&self.key), self.who.clone());
        *self = Self::unlocked(self.document, key, who, keeper);
        for step in steps {
            self.replica.receive_sealed(step.clone(), &AllowAll).unwrap();
        }
    }

    /// A step that types `text` after the character `after`, sealed: made without any lock entry, as by an author
    /// who had seen none.
    pub(crate) fn types_after(&mut self, after: Dot, text: &str) -> SealedStep {
        self.make(Some(after), text)
    }

    /// How far the author has the steps of each opening.
    pub(crate) fn version_vector(&self) -> &claudia_core::replication::VersionVector {
        self.replica.history().version_vector()
    }
}

/// What opens and seals for `who`, in the opening of `key`, of the document `document` that `keeper` keeps.
fn seals(document: Dot, key: &Arc<OpeningKey>, who: &Writer, keeper: &Keeper<MemoryStore>) -> Arc<dyn Seals> {
    let (user, signing, people) = who;
    let who = (*user, Arc::clone(signing));
    sealed_document::seals(document, key, who, people, &keeper.openings().unwrap())
}

//! A document as the program keeps it, made without the program: sealed, signed by its opening, and founded by Ana (D3274). Its id is made
//! from a key drawn for it, so it is another in every run.

#![allow(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use claudia_core::people::People;
use claudia_core::replication::{
    AllowAll, AuthorId, Dot, Key, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica,
};
use claudia_core::storage::{Keeper, PeopleRecordId, SealedOpening, SealedStep, Seals, Store};
use claudia_encrypt::{DeviceId, EpochKeys, OpeningKey, SigningKeyPair};
use claudia_server::host::Sealing;
use claudia_server::program::DocumentId;
use claudia_server::sealed::{DocumentBytes, DocumentSeals, Openers, OwnOpening};

/// Each test file that shares this uses a part of it: the rest is named here, so that it doesn't count as dead.
const _: () = {
    let _ = (NewDocument::draw, NewDocument::make, NewDocument::author);
    let _ = (nothing_but_a_paragraph, records_before);
    let _ = read::<claudia_core::storage::MemoryStore>;
};

/// A document to be made, with the key of the opening that creates it.
pub(crate) struct NewDocument {
    pub(crate) id: DocumentId,
    key: Arc<OpeningKey>,
}

/// Some device.
pub(crate) const DEVICE: DeviceId = DeviceId([4; 32]);

impl NewDocument {
    pub(crate) fn draw() -> Self {
        let key = OpeningKey::draw().unwrap();
        let opening = OpeningId::from_bytes(key.id());
        Self {
            id: DocumentId::of_creating_step(Dot { opening, counter: 1 }),
            key: Arc::new(key),
        }
    }

    /// Who makes it: Ana.
    pub(crate) fn author(&self) -> AuthorId {
        crate::signed_in::founding_author(self.id)
    }

    /// Makes it in the data folder `data`, starting with `start`, no program running on it: the replica that made it.
    pub(crate) fn make(&self, data: &Path, start: Primitives) -> Replica<claudia_document_file::JsonLinesStore> {
        self.make_in(crate::claudia_file::open(data, &self.id.to_string()).unwrap(), start)
    }

    /// Makes it in `store`, which is empty, starting with `start`: the replica that made it.
    pub(crate) fn make_in<S: Store<Error: std::fmt::Debug> + std::fmt::Debug>(
        &self,
        mut store: S,
        start: Primitives,
    ) -> Replica<S> {
        crate::signed_in::add_people(&mut store, self.id);
        let document = self.id.creating_step();
        let (keeper, _) = Keeper::open_checked(store, Sealing::new(document, DEVICE).checks()).unwrap();
        let people = crate::signed_in::founders_people(self.id).unwrap();
        let holder = crate::signed_in::founder(self.id).holder();
        let seals = seals(document, &self.key, (holder.user, holder.signing), &people, &[]);
        let mut replica = Replica::unlock_sealed(document.opening, keeper, Some(seals), &AllowAll).unwrap();
        replica.create(holder.user, 0, start, &AllowAll).unwrap();
        keep_records(replica.store());
        replica
    }
}

/// What opens and seals for `user`, who signs with their pair, in the opening of `key` of the document `document`, whose openings have
/// `records`: everybody taken at their word.
pub(crate) fn seals(
    document: Dot,
    key: &Arc<OpeningKey>,
    (user, signing): (AuthorId, Arc<SigningKeyPair>),
    people: &People,
    records: &[SealedOpening],
) -> Arc<dyn Seals> {
    let keys = keys(DocumentId::of_creating_step(document));
    let mut openers = Openers::default();
    openers.believe(records, &keys);
    let own = OwnOpening {
        key: Arc::clone(key),
        user,
        signing,
        device: DEVICE,
        knew: people.owners_heads().clone(),
    };
    let epoch = (people.first_record(), keys);
    Arc::new(DocumentSeals::new(document, epoch, openers, Some(own)))
}

/// The records of all openings the tests made, so that steps can be handed around by themselves.
static RECORDS: Mutex<BTreeMap<OpeningId, SealedOpening>> = Mutex::new(BTreeMap::new());

/// Remembers the records of openings in `store`.
pub(crate) fn keep_records(store: &impl Store<Error: std::fmt::Debug>) {
    let records = store.openings().unwrap().into_iter().map(|record| (record.id, record));
    let mut kept = RECORDS.lock().unwrap_or_else(PoisonError::into_inner);
    kept.extend(records);
}

/// The records that go before `steps`: of each opening whose first step is among them (D3274).
pub(crate) fn records_before(steps: &[SealedStep]) -> Vec<SealedOpening> {
    let kept = RECORDS.lock().unwrap_or_else(PoisonError::into_inner);
    let first = steps.iter().filter(|step| step.id.counter == 1);
    first.filter_map(|step| kept.get(&step.id.opening).cloned()).collect()
}

/// What a new, empty document starts with (D3045).
pub(crate) fn nothing_but_a_paragraph() -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: PARAGRAPH_BREAK.to_string(),
    }])
}

fn keys(id: DocumentId) -> EpochKeys {
    EpochKeys::known_to_everybody(DocumentBytes::of(id.creating_step()).as_bytes())
}

/// What `store` has of the document `id`, everybody taken at their word.
pub(crate) fn read<S: Store<Error: std::fmt::Debug> + std::fmt::Debug>(id: DocumentId, store: S) -> Replica<S> {
    let document = id.creating_step();
    let (keeper, _) = Keeper::open_checked(store, Sealing::new(document, DEVICE).checks()).unwrap();
    let mut openers = Openers::default();
    openers.believe(&keeper.openings().unwrap(), &keys(id));
    let seals = DocumentSeals::new(document, (PeopleRecordId([0; 32]), keys(id)), openers, None);
    Replica::unlock_sealed(OpeningId::from_random(5), keeper, Some(Arc::new(seals)), &AllowAll).unwrap()
}

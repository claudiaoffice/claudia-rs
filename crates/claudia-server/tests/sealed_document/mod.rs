//! A document as the program keeps it, made without the program: sealed, signed by its opening, and founded by Ana (D3274). Its id is made
//! from a key drawn for it, so it is another in every run.

#![allow(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use claudia_core::replication::{
    AllowAll, AuthorId, Dot, Key, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica,
};
use claudia_core::storage::{Keeper, KeptPeople, PeopleRecordId, SealedOpening, SealedStep, Seals, Store};
use claudia_encrypt::{DeviceId, KeySlotTry, OpeningKey, open_key_slot};
use claudia_server::host::{Sealing, SlotHolder};
use claudia_server::program::DocumentId;
use claudia_server::sealed::{
    DocumentBytes, DocumentSeals, EpochsNow, Keyring, Openers, OwnKeys, OwnOpening, PeoplePart,
};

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
        let holder = crate::signed_in::founder(self.id).holder();
        let part = crate::signed_in::founders_part(self.id);
        let seals = seals(&self.key, &holder, &part, &[]);
        let mut replica = Replica::unlock_sealed(document.opening, keeper, Some(seals), &AllowAll).unwrap();
        replica.create(holder.user, 0, start, &AllowAll).unwrap();
        keep_records(replica.store());
        replica
    }
}

/// What opens and seals for `who`, who reads the people part `part`, in the opening of `key` of their document, whose openings have `records`:
/// everybody taken at their word.
pub(crate) fn seals(
    key: &Arc<OpeningKey>,
    who: &SlotHolder,
    part: &PeoplePart,
    records: &[SealedOpening],
) -> Arc<dyn Seals> {
    let people = part.people(who.first_people_record).unwrap();
    let openers = Openers::default();
    let keyring = keyring(who, part);
    openers.believe(records, &keyring);
    let own = OwnOpening {
        key: Arc::clone(key),
        user: who.user,
        signing: Arc::clone(&who.signing),
        device: DEVICE,
        knew: people.owners_heads().clone(),
        secret: who.own.secret.clone(),
    };
    Arc::new(DocumentSeals::new(who.document, keyring, openers, Some(own)))
}

/// The keys that `who` reads and writes with, by the people part `part`.
fn keyring(who: &SlotHolder, part: &PeoplePart) -> Keyring {
    let people = part.people(who.first_people_record).unwrap();
    let keyring = Keyring::default();
    EpochsNow::of(part, &people, who.user).unwrap().hang_on(part, &keyring);
    keyring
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

/// What `store` has of the document `id`, as its founder reads it, everybody taken at their word.
pub(crate) fn read<S: Store<Error: std::fmt::Debug> + std::fmt::Debug>(id: DocumentId, store: S) -> Replica<S> {
    let document = id.creating_step();
    let (keeper, _) = Keeper::open_checked(store, Sealing::new(document, DEVICE).checks()).unwrap();
    let (holder, part) = reader(id, &keeper.store().people().unwrap());
    let (openers, keyring) = (Openers::default(), keyring(&holder, &part));
    openers.believe(&keeper.openings().unwrap(), &keyring);
    let seals = DocumentSeals::new(document, keyring, openers, None);
    Replica::unlock_sealed(OpeningId::from_random(5), keeper, Some(Arc::new(seals)), &AllowAll).unwrap()
}

/// Who opens the document `id` with the password of every user of the tests, by the people part `kept`; its founder, where nobody does by that, as
/// somebody changed it or it isn't there.
fn reader(id: DocumentId, kept: &KeptPeople) -> (SlotHolder, Arc<PeoplePart>) {
    let founder = || {
        (
            crate::signed_in::founder(id).holder(),
            crate::signed_in::founders_part(id),
        )
    };
    let slots: Vec<&[u8]> = kept.key_slots.iter().map(|slot| slot.bytes.as_slice()).collect();
    let salt = claudia_server::sign_in::salt_of(id);
    let tried = open_key_slot(&slots, salt, "Ana", crate::signed_in::PASSWORD);
    let Ok(KeySlotTry::Opened { mut slots, .. }) = tried else {
        return founder();
    };
    let (_, content) = slots.remove(0);
    let (user, first) = (AuthorId(content.user), PeopleRecordId(content.first_people_record));
    let (own, signing) = OwnKeys::of_slot(content);
    let holder = SlotHolder {
        document: id.creating_step(),
        user,
        first_people_record: first,
        signing: Arc::new(signing),
        own: Arc::new(own),
    };
    let mut part = PeoplePart::new(DocumentBytes::of(holder.document), Arc::clone(&holder.own));
    part.take_in(kept);
    if part.people(first).is_none() || part.read().keys.epochs().next().is_none() {
        return founder();
    }
    (holder, Arc::new(part))
}

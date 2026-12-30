//! A document kept and read through the kernel with the real cryptography: what a locked device checks, and who counts as the author.

use std::sync::Arc;

use claudia_core::people::{People, PeopleChange, PeopleRecord};
use claudia_core::replication::{AllowAll, Branch, Replica, VersionVector};
use claudia_core::storage::{Keeper, MemoryStore, SealedOpening, SealedStep, Seals, Store};
use claudia_encrypt::{ReceivingKeyPair, Secret};

use super::*;
use crate::people_records;

/// Somebody with their keys.
struct Person {
    signing: Arc<SigningKeyPair>,
    receiving: ReceivingKeyPair,
}

impl Person {
    fn draw() -> Self {
        Self {
            signing: Arc::new(SigningKeyPair::draw().unwrap()),
            receiving: ReceivingKeyPair::draw().unwrap(),
        }
    }

    fn user(&self) -> AuthorId {
        people_records::user_of(&people_records::public_key(&self.signing))
    }
}

/// The people of a document that `ana` founded, and its records.
fn founded(document: Dot, ana: &Person) -> (People, BTreeMap<PeopleRecordId, PeopleRecord>) {
    let record = PeopleRecord {
        signer: people_records::public_key(&ana.signing),
        knew: [].into(),
        change: PeopleChange::Founded {
            document,
            user: ana.user(),
            name: "Ana".to_owned(),
            keys: people_records::public_keys(&ana.signing, &ana.receiving).unwrap(),
        },
    };
    let first = people_records::id_of(&people_records::signed(&record, &ana.signing).unwrap());
    let records = [(first, record)].into();
    (People::of(first, &records).unwrap(), records)
}

fn typing(text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: text.to_owned(),
    }])
}

/// A document that Ana made, "Thesis".
struct Thesis {
    ana: Person,
    document: Dot,
    people: People,
    records: BTreeMap<PeopleRecordId, PeopleRecord>,
    key: Arc<OpeningKey>,
    /// Those of its one epoch.
    keys: EpochKeys,
}

const EPOCH: PeopleRecordId = PeopleRecordId([6; 32]);

impl Thesis {
    fn new() -> Self {
        let ana = Person::draw();
        let key = Arc::new(OpeningKey::draw().unwrap());
        let document = Dot {
            opening: OpeningId::from_bytes(key.id()),
            counter: 1,
        };
        let (people, records) = founded(document, &ana);
        Self {
            ana,
            document,
            people,
            records,
            key,
            keys: EpochKeys::draw().unwrap(),
        }
    }

    fn keyring(&self) -> Keyring {
        Keyring::of(EPOCH, self.keys.clone())
    }

    /// `keeper`, unlocked in the opening `key` that says to be `user`'s and is signed with `signing`.
    fn unlock(&self, keeper: Keeper<MemoryStore>, key: &Arc<OpeningKey>, user: AuthorId, signing: &Person) -> Replica {
        let openers = Openers::default();
        for record in keeper.openings().unwrap() {
            openers.judge(&record, &self.keyring(), &self.people, &self.records);
        }
        let own = OwnOpening {
            key: Arc::clone(key),
            user,
            signing: Arc::clone(&signing.signing),
            device: DeviceId([4; 32]),
            knew: self.people.owners_heads().clone(),
            secret: Secret::new([user.0.to_be_bytes()[7]; 32]),
        };
        let seals: Arc<dyn Seals> = Arc::new(DocumentSeals::new(self.document, self.keyring(), openers, Some(own)));
        let opening = OpeningId::from_bytes(key.id());
        Replica::unlock_sealed(opening, keeper, Some(seals), &AllowAll).unwrap()
    }

    fn keeper(&self, store: MemoryStore) -> (Keeper<MemoryStore>, Vec<claudia_core::storage::TakenBack>) {
        Keeper::open_checked(store, Arc::new(DocumentChecks::new(self.document))).unwrap()
    }

    /// Ana typed three times, claimed what she typed and let it go.
    fn written(&self) -> Replica {
        let (keeper, _) = self.keeper(MemoryStore::default());
        let user = self.ana.user();
        let mut replica = self.unlock(keeper, &self.key, user, &self.ana);
        replica.create(user, 5, typing("one"), &AllowAll).unwrap();
        for text in ["two", "three"] {
            let step = replica.make(user, 6, typing(text), &AllowAll).unwrap().id;
            let claim = replica
                .claim(user, 7, &Branch::Main, vec![DotRange::of(step)])
                .unwrap()
                .id;
            replica.release(user, 8, claim).unwrap();
        }
        replica
    }
}

#[test]
fn a_document_reads_again_as_it_was_written_and_nothing_of_it_is_in_the_clear() {
    let thesis = Thesis::new();
    let written = thesis.written();
    let (keeper, taken_back) = thesis.keeper(written.store().clone());
    assert_eq!(taken_back, []);
    let steps = keeper.store().missing_from(&VersionVector::default()).unwrap();
    assert!(
        steps
            .iter()
            .all(|step| !step.bytes.windows(3).any(|bytes| bytes == b"two"))
    );
    let again = Arc::new(OpeningKey::draw().unwrap());
    let read = thesis.unlock(keeper, &again, thesis.ana.user(), &thesis.ana);
    assert_eq!(read.content(), written.content());
    assert_eq!(read.history().steps(), written.history().steps());
    assert_eq!(read.lock_entries(), written.lock_entries());
}

/// Must not break: E18.9. The key risk of a signed opening: Carla writes, and it counts as Ana's.
#[test]
fn must_not_break_what_somebody_makes_in_anothers_name_is_never_read() {
    let thesis = Thesis::new();
    let (ana, carla) = (thesis.ana.user(), Person::draw());
    let hers = Arc::new(OpeningKey::draw().unwrap());
    let (keeper, _) = thesis.keeper(thesis.written().store().clone());
    let mut pretends = thesis.unlock(keeper, &hers, ana, &carla);
    pretends.make(ana, 9, typing("Ana agrees"), &AllowAll).unwrap();
    // Her claudia signed all of it as an opening does: a locked device can't tell.
    let (keeper, taken_back) = thesis.keeper(pretends.store().clone());
    assert_eq!((keeper.number_kept(), taken_back), (4, vec![]));
    let again = Arc::new(OpeningKey::draw().unwrap());
    let read = thesis.unlock(keeper, &again, ana, &thesis.ana);
    assert_eq!((read.history().steps().len(), read.history().buffered()), (3, 1));
}

/// A record of somebody nobody has heard of yet, as the one that lets them in is on its way.
#[test]
fn what_somebody_unknown_makes_waits_until_the_people_know_them() {
    let thesis = Thesis::new();
    let ben = Person::draw();
    let bens = Arc::new(OpeningKey::draw().unwrap());
    let (keeper, _) = thesis.keeper(thesis.written().store().clone());
    let mut with_ben = thesis.unlock(keeper, &bens, ben.user(), &ben);
    with_ben.make(ben.user(), 9, typing("Hello Ana"), &AllowAll).unwrap();
    let records = with_ben.store().openings().unwrap();
    let openers = Openers::default();
    let judged: Vec<bool> = records
        .iter()
        .map(|record| openers.judge(record, &thesis.keyring(), &thesis.people, &thesis.records))
        .collect();
    assert_eq!(judged, [true, false], "Ana's, and Ben's");
    let seals = DocumentSeals::new(thesis.document, thesis.keyring(), openers, None);
    let step = with_ben
        .store()
        .step(with_ben.history().steps()[3].id)
        .unwrap()
        .unwrap();
    assert_eq!(seals.open_step(&step), claudia_core::storage::Opened::Waits);
    assert!(seals.opening_record().is_err(), "it only reads");
    let openers = Openers::default();
    openers.believe(&records, &thesis.keyring());
    let seals = DocumentSeals::new(thesis.document, thesis.keyring(), openers, None);
    assert!(matches!(seals.open_step(&step), claudia_core::storage::Opened::Read(step) if step.author == ben.user()));
}

/// Ben signs with new keys, which a record says that is still on its way: what he makes is not passed over for good, but waits for it.
#[test]
fn an_opening_not_signed_by_the_key_known_waits_for_the_records_it_names() {
    let thesis = Thesis::new();
    let new_keys = Person::draw();
    let key = Arc::new(OpeningKey::draw().unwrap());
    let (keeper, _) = thesis.keeper(MemoryStore::default());
    let mut replica = thesis.unlock(keeper, &key, thesis.ana.user(), &new_keys);
    let made = replica
        .create(thesis.ana.user(), 5, typing("one"), &AllowAll)
        .unwrap()
        .id;
    let step = replica.store().step(made).unwrap().unwrap();
    let record = replica.store().openings().unwrap().remove(0);
    let openers = Openers::default();
    // Copies share what is known.
    let seals = DocumentSeals::new(thesis.document, thesis.keyring(), openers.clone(), None);
    assert!(!openers.judge(&record, &thesis.keyring(), &thesis.people, &BTreeMap::new()));
    assert_eq!(seals.open_step(&step), claudia_core::storage::Opened::Waits);
    assert!(openers.judge(&record, &thesis.keyring(), &thesis.people, &thesis.records));
    assert_eq!(seals.open_step(&step), claudia_core::storage::Opened::Never);
}

/// Must not break: E18.9. The key risk of a new epoch: somebody types with its keys before they reached another device, which then takes the words for
/// junk, or never looks at them again.
#[test]
fn must_not_break_what_is_sealed_with_keys_that_are_still_to_come_is_read_once_they_are_here() {
    use claudia_core::storage::Opened;

    let thesis = Thesis::new();
    let (keeper, _) = thesis.keeper(thesis.written().store().clone());
    let key = Arc::new(OpeningKey::draw().unwrap());
    let opening = OpeningId::from_bytes(key.id());
    let own = OwnOpening {
        key,
        user: thesis.ana.user(),
        signing: Arc::clone(&thesis.ana.signing),
        device: DeviceId([4; 32]),
        knew: BTreeSet::new(),
        secret: Secret::new([1; 32]),
    };
    let writes = thesis.keyring();
    let openers = Openers::default();
    for record in keeper.openings().unwrap() {
        assert!(openers.judge(&record, &writes, &thesis.people, &thesis.records));
    }
    let seals = Arc::new(DocumentSeals::new(thesis.document, writes.clone(), openers, Some(own)));
    let mut replica = Replica::unlock_sealed(opening, keeper, Some(seals), &AllowAll).unwrap();
    let mut make = |text| {
        let made = replica.make(thesis.ana.user(), 9, typing(text), &AllowAll).unwrap().id;
        replica.store().step(made).unwrap().unwrap()
    };
    let before = make("old");
    let (next, new_keys) = (PeopleRecordId([7; 32]), EpochKeys::draw().unwrap());
    let both: BTreeMap<_, _> = [(EPOCH, thesis.keys.clone()), (next, new_keys)].into();
    writes.set(both.clone(), Some(next));
    let after = make("new");
    let named = |step: &SealedStep| read_entry(Stream::Steps, &step.bytes).unwrap().epoch;
    assert_eq!((named(&before), named(&after)), (None, Some(next)));

    // Another device has the old keys only.
    let (theirs, openers) = (thesis.keyring(), Openers::default());
    let record = replica.store().opening(opening).unwrap().unwrap();
    assert!(openers.judge(&record, &theirs, &thesis.people, &thesis.records));
    let seals = DocumentSeals::new(thesis.document, theirs.clone(), openers, None);
    assert!(matches!(seals.open_step(&before), Opened::Read(_)));
    assert_eq!(theirs.no_longer_lacked(), []);
    assert_eq!(seals.open_step(&after), Opened::Waits);
    theirs.set(both, Some(next));
    assert_eq!(theirs.no_longer_lacked(), [opening], "it is to be looked at again");
    assert!(matches!(seals.open_step(&after), Opened::Read(_)));
    // Nobody can judge an opening whose own epoch's keys they lack.
    assert!(!Openers::default().judge(&record, &Keyring::default(), &thesis.people, &thesis.records));
}

#[test]
fn bytes_kept_under_another_counter_or_opening_are_none() {
    let thesis = Thesis::new();
    let written = thesis.written();
    let steps = written.store().missing_from(&VersionVector::default()).unwrap();
    let (keeper, _) = thesis.keeper(written.store().clone());
    let renamed = SealedStep {
        id: steps[1].id,
        bytes: steps[2].bytes.clone(),
    };
    assert!(keeper.read_step(&renamed).is_err());
    let record = &written.store().openings().unwrap()[0];
    let (mut keeper, _) = thesis.keeper(MemoryStore::default());
    let renamed = SealedOpening {
        id: OpeningId::from_random(1),
        bytes: record.bytes.clone(),
    };
    assert!(!keeper.keep_opening(renamed).unwrap());
    // Nor does a record of another document count here.
    let (mut other, _) = Thesis::new().keeper(MemoryStore::default());
    assert!(!other.keep_opening(record.clone()).unwrap());
    assert!(keeper.keep_opening(record.clone()).unwrap());
}

proptest! {
    #![proptest_config(ProptestConfig { cases: ProptestConfig::default().cases / 4, ..ProptestConfig::default() })]

    /// Must not break: E18.9. The key risk of a changed file: it shows other words than were written, or breaks claudia.
    #[test]
    fn must_not_break_a_file_changed_anywhere_shows_the_same_or_less(
        which in any::<prop::sample::Index>(), at in any::<prop::sample::Index>(), change in 1..=255_u8
    ) {
        let thesis = Thesis::new();
        let written = thesis.written();
        let (mut steps, mut locks, mut openings) = (
            written.store().missing_from(&VersionVector::default()).unwrap(),
            written.store().locks().unwrap(),
            written.store().openings().unwrap(),
        );
        {
            let mut all: Vec<&mut Vec<u8>> = steps.iter_mut().map(|step| &mut step.bytes).collect();
            all.extend(locks.iter_mut().map(|entry| &mut entry.bytes));
            all.extend(openings.iter_mut().map(|record| &mut record.bytes));
            let which = which.index(all.len());
            let at = at.index(all[which].len());
            all[which][at] ^= change;
        }
        let mut store = MemoryStore::default();
        for record in openings {
            store.add_opening(record).unwrap();
        }
        for step in steps {
            store.append(step).unwrap();
        }
        for entry in locks {
            store.append_lock(entry).unwrap();
        }
        let (keeper, taken_back) = thesis.keeper(store);
        prop_assert_eq!(taken_back.len(), 1);
        let again = Arc::new(OpeningKey::draw().unwrap());
        let read = thesis.unlock(keeper, &again, thesis.ana.user(), &thesis.ana);
        let number = read.history().steps().len();
        prop_assert_eq!(read.history().steps(), &written.history().steps()[..number]);
        for entry in read.lock_entries() {
            prop_assert!(written.lock_entries().contains(&entry));
        }
        // The other device still has all of it.
        let mut read = read;
        read.keeper_mut().take_back(&taken_back).unwrap();
        for record in written.store().openings().unwrap() {
            read.keeper_mut().keep_opening(record).unwrap();
        }
        let mut keeper = read.into_keeper();
        for step in written.store().missing_from(&VersionVector::default()).unwrap() {
            let envelope = keeper.read_step(&step).unwrap();
            keeper.keep_step(envelope, step).unwrap();
        }
        let read = thesis.unlock(keeper, &again, thesis.ana.user(), &thesis.ana);
        prop_assert_eq!(read.content(), written.content());
    }
}

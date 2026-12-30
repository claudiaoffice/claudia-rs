//! A sealed document between devices (D3274): what a locked one takes from a device nobody vouches for, which step goes first, and the key
//! that a new document's id is made from.

use std::sync::Arc;

use claudia_core::replication::{Branch, DotRange, Primitives};
use claudia_core::storage::{Keeper, SealedLock, SealedOpening, Seals};
use claudia_encrypt::{DeviceId, OpeningKey};

use super::*;
use crate::Error;
use crate::host::connections::{ConnectionChannels, ConnectionRequest};
use crate::host::{PeopleBytes, Sealing, ToPeer};
use crate::program::DocumentId;
use crate::sealed_document::{DEVICE, NewDocument, nothing_but_a_paragraph, seals};
use crate::signed_in::{add_people, founder, founders_people};

/// What seals in one more opening of Ana's of the document `id`, to which `records` are known, and the opening.
fn another_opening(id: DocumentId, records: &[SealedOpening]) -> (OpeningId, Arc<dyn Seals>) {
    let key = Arc::new(OpeningKey::draw().unwrap());
    let ana = founder(id).holder();
    let people = founders_people(id).unwrap();
    let seals = seals(id.creating_step(), &key, (ana.user, ana.signing), &people, records);
    (OpeningId::from_bytes(key.id()), seals)
}

/// `store`, in which one more opening of Ana's typed `count` times.
fn typed_in_another_opening(id: DocumentId, store: MemoryStore, count: usize) -> MemoryStore {
    let checks = Sealing::new(id.creating_step(), DEVICE).checks();
    let (keeper, _) = Keeper::open_checked(store, checks).unwrap();
    let (opening, seals) = another_opening(id, &keeper.openings().unwrap());
    let mut replica = Replica::unlock_sealed(opening, keeper, Some(seals), &AllowAll).unwrap();
    for _ in 0..count {
        replica
            .make(founder(id).holder().user, 0, typing("a"), &AllowAll)
            .unwrap();
    }
    replica.store().clone()
}

fn sealed_host(scratch: &Scratch, id: DocumentId, sealing: Sealing, store: MemoryStore) -> DocumentHost<MemoryStore> {
    let folder = DocumentFolder::open(&scratch.0, scratch.0.join("Letter.claudia")).unwrap();
    DocumentHost::open_sealed(folder.of_document(id), &Settings::default(), Some(sealing), |_| {
        Ok(store)
    })
    .unwrap()
}

/// A document of Ana's with `count` steps of another opening of hers, and a store with its records of openings and people alone.
fn written(count: usize) -> (DocumentId, Vec<SealedStep>, MemoryStore) {
    let new = NewDocument::draw();
    let made = new.make_in(MemoryStore::default(), nothing_but_a_paragraph());
    let whole = typed_in_another_opening(new.id, made.store().clone(), count);
    let mut without_steps = MemoryStore::default();
    add_people(&mut without_steps, new.id);
    for record in whole.openings().unwrap() {
        without_steps.add_opening(record).unwrap();
    }
    let steps = whole.missing_from(&claudia_core::replication::VersionVector::default());
    (new.id, steps.unwrap(), without_steps)
}

/// Must not break: E18.9. The key risk of a device that relays while nobody is signed in: a stranger fills its disk, or keeps out what comes from
/// others. What was passed over is asked for as Ana signs in.
#[test]
fn must_not_break_a_stranger_brings_only_so_many_openings_until_somebody_signs_in() {
    const MOST: usize = 4096;
    let (id, steps, mut store) = written(0);
    store.append(steps[0].clone()).unwrap();
    let scratch = Scratch::new("junk");
    let mut host = sealed_host(&scratch, id, Sealing::new(id.creating_step(), DEVICE), store);
    let [stranger, anas] = [8, 9].map(|device| {
        let to = ToPeer {
            device: DeviceId([device; 32]),
            replaces_one: false,
        };
        let (connection, have, _) = host.attach_connection(to, NOW);
        host.catch_up(connection, &have, 0).unwrap();
        host.caught_up_received(connection, NOW);
        connection
    });
    let record = |_| another_opening(id, &[]).1.opening_record().unwrap();
    let records: Vec<SealedOpening> = (0..MOST + 2).map(record).collect();
    let here = |host: &DocumentHost<MemoryStore>, records: &[SealedOpening]| {
        let ids: Vec<OpeningId> = records.iter().map(|record| record.id).collect();
        host.opening_records(&ids).unwrap().len()
    };

    host.take_openings(Some(stranger), records[..=MOST].to_vec(), NOW);
    assert_eq!(here(&host, &records), MOST);
    host.take_openings(Some(anas), records[MOST + 1..].to_vec(), NOW);
    assert_eq!(here(&host, &records[MOST + 1..]), 1, "from her other device");

    let output = host.sign_in(founder(id).holder(), NOW).unwrap();
    let is_asked = |event: &(ConnectionKey, ConnectionEvent)| {
        event.0 == stranger && matches!(event.1, ConnectionEvent::AskAnew(_))
    };
    assert!(output.connections.iter().any(is_asked));
    host.take_openings(Some(stranger), records.clone(), NOW);
    assert_eq!(here(&host, &records), MOST + 2);
}

/// In a file that somebody changed, the document's first step can have come again after others; a first copy takes nothing before it.
#[test]
fn the_creating_step_goes_first_wherever_it_stands() {
    let (id, steps, mut store) = written(3);
    let (creating, others) = steps.split_first().unwrap();
    for step in others.iter().chain([creating]) {
        store.append(step.clone()).unwrap();
    }
    let scratch = Scratch::new("creating-first");
    let mut host = sealed_host(&scratch, id, Sealing::new(id.creating_step(), DEVICE), store);
    let (connection, ..) = host.attach_connection(ToPeer::SOME, NOW);
    let part = host.catch_up(connection, &Have::default(), 0).unwrap();
    assert_eq!(part, CatchUpPart::LastSteps(steps.clone()));
    // Asked anew, it is offered everything again.
    let part = host.catch_up(connection, &Have::default(), 0).unwrap();
    assert_eq!(part, CatchUpPart::LastSteps(steps));
}

/// It comes again while another device is being caught up: that one gets it too.
#[test]
fn a_creating_step_that_comes_during_catch_up_is_offered_in_it() {
    let (id, steps, mut store) = written(PART_STEPS + 50);
    let (creating, others) = steps.split_first().unwrap();
    for step in others {
        store.append(step.clone()).unwrap();
    }
    let scratch = Scratch::new("creating-during");
    let mut host = sealed_host(&scratch, id, Sealing::new(id.creating_step(), DEVICE), store);
    let (connection, ..) = host.attach_connection(ToPeer::SOME, NOW);
    let nothing = Have::default();
    let first = host.catch_up(connection, &nothing, 0).unwrap();
    assert_eq!(first, CatchUpPart::Steps(others[..PART_STEPS].to_vec()));
    host.receive(None, creating, NOW).unwrap();
    let last = host.catch_up(connection, &nothing, PART_STEPS).unwrap();
    let rest = others[PART_STEPS..].iter().chain([creating]).cloned().collect();
    assert_eq!(last, CatchUpPart::LastSteps(rest));
}

/// The id of a new document is made from the key of the opening that creates it: were the key used up by a sign-in that failed, nobody
/// could create the document any more.
#[test]
fn a_sign_in_that_failed_uses_up_no_new_documents_key() {
    let key = OpeningKey::draw().unwrap();
    let opening = OpeningId::from_bytes(key.id());
    let id = DocumentId::of_creating_step(Dot { opening, counter: 1 });
    let sealing = Sealing::new(id.creating_step(), DEVICE).creating_with(key);
    let mut store = MemoryStore::default();
    add_people(&mut store, id);
    let scratch = Scratch::new("key-kept");
    let mut host = sealed_host(&scratch, id, sealing, store);
    let refused = host.sign_in(founder(id).holder(), NOW);
    assert!(matches!(refused, Err(Error::UnfinishedDocument)), "{refused:?}");
    let nothing_new = PeopleBytes::default();
    host.found(founder(id).holder(), nothing_new, NOW).unwrap();
    assert_eq!(host.folder.opening(), opening);
    let ana = founder(id).holder().user;
    let replica = host.replica_mut().unwrap();
    replica.create(ana, 0, Primitives::default(), &AllowAll).unwrap();
    // The next opening has a key of its own.
    host.lock(NOW);
    host.sign_in(founder(id).holder(), NOW).unwrap();
    assert_ne!(host.folder.opening(), opening);
}

/// A document of Ana's, a store with nothing but its creating step, and what another opening of hers made then: its record, a step longer than a
/// mebibyte, and two claims.
struct Another {
    id: DocumentId,
    store: MemoryStore,
    record: SealedOpening,
    step: SealedStep,
    claims: [SealedLock; 2],
}

impl Another {
    fn made() -> Self {
        let (id, steps, mut store) = written(0);
        store.append(steps[0].clone()).unwrap();
        let checks = Sealing::new(id.creating_step(), DEVICE).checks();
        let (keeper, _) = Keeper::open_checked(store.clone(), checks).unwrap();
        let (opening, seals) = another_opening(id, &keeper.openings().unwrap());
        let mut replica = Replica::unlock_sealed(opening, keeper, Some(seals), &AllowAll).unwrap();
        let ana = founder(id).holder().user;
        let long = "a".repeat(1_100_000);
        let typed = replica.make(ana, 0, typing(&long), &AllowAll).unwrap().id;
        for step in [typed, id.creating_step()] {
            replica.claim(ana, 0, &Branch::Main, vec![DotRange::of(step)]).unwrap();
        }
        Self {
            id,
            store,
            record: replica.store().opening(opening).unwrap().unwrap(),
            step: replica.store().step(typed).unwrap().unwrap(),
            claims: replica.store().locks().unwrap().try_into().unwrap(),
        }
    }

    fn host(&self, scratch: &Scratch) -> DocumentHost<MemoryStore> {
        let sealing = Sealing::new(self.id.creating_step(), DEVICE);
        sealed_host(scratch, self.id, sealing, self.store.clone())
    }
}

fn locks(entries: &[&SealedLock]) -> LockEntries {
    LockEntries {
        entries: entries.iter().map(|&entry| entry.clone()).collect(),
        floor: None,
    }
}

/// What a device brings counts once, however often it is sent, and nothing does once Ana can tell what it is: else an honest device that
/// goes on sending would be shut out.
#[test]
fn what_a_device_brings_counts_once_and_only_while_nobody_is_signed_in() {
    let device = DeviceId([8; 32]);
    let another = Another::made();
    let scratch = Scratch::new("counted");
    let mut host = another.host(&scratch);
    let to = ToPeer {
        device,
        replaces_one: false,
    };
    let (connection, ..) = host.attach_connection(to, NOW);
    host.take_openings(Some(connection), vec![another.record.clone()], NOW);
    let [first, second] = &another.claims;
    let bytes = another.step.bytes.len() + first.bytes.len() + second.bytes.len();
    for _ in 0..2 {
        host.receive(Some(connection), &another.step, NOW).unwrap();
        // The second waits for the first as it comes, and comes again meanwhile.
        for claim in [second, second, first, first] {
            host.receive_locks(Some(connection), &locks(&[claim]), NOW).unwrap();
        }
        assert_eq!(host.new_openings.brought_by(device), (1, bytes));
    }
    let have = host.have();
    assert!(have.steps.contains(another.step.id));
    assert!(have.locks.contains(second.id));

    let scratch = Scratch::new("not-counted");
    let mut host = another.host(&scratch);
    host.sign_in(founder(another.id).holder(), NOW).unwrap();
    let (connection, ..) = host.attach_connection(to, NOW);
    host.take_openings(Some(connection), vec![another.record.clone()], NOW);
    host.receive(Some(connection), &another.step, NOW).unwrap();
    assert!(host.have().steps.contains(another.step.id));
    assert_eq!(host.new_openings.brought_by(device), (0, 0));
}

/// An honest device can have it from a file that somebody changed: the connection stays.
#[test]
fn bytes_that_are_no_step_are_passed_over_in_a_sealed_document() {
    let another = Another::made();
    let scratch = Scratch::new("no-step");
    let mut host = another.host(&scratch);
    let (connection, ..) = host.attach_connection(ToPeer::SOME, NOW);
    let none = SealedStep {
        bytes: Vec::new(),
        ..another.step
    };
    let output = host.receive(Some(connection), &none, NOW).unwrap();
    assert_eq!(output.connections, []);
}

/// A device that was asked in vain several times is asked again once it brought something: a lock entry too, but none that is passed over.
#[test]
fn a_connection_that_brought_a_lock_entry_is_worth_asking_again() {
    let another = Another::made();
    let scratch = Scratch::new("worth-asking");
    let mut host = another.host(&scratch);
    let (connection, ..) = host.attach_connection(ToPeer::SOME, NOW);
    let claim = locks(&[&another.claims[0]]);
    while host.connections.is_worth_asking(connection) {}
    // Its opening's record is not here.
    host.receive_locks(Some(connection), &claim, NOW).unwrap();
    assert!(!host.connections.is_worth_asking(connection));
    host.take_openings(Some(connection), vec![another.record.clone()], NOW);
    host.receive_locks(Some(connection), &claim, NOW).unwrap();
    assert!(host.connections.is_worth_asking(connection));
}

/// A folder copied or named anew must not serve one document under another's id.
#[test]
fn a_document_in_the_folder_of_another_is_refused() {
    let scratch = Scratch::new("other-document");
    let folder = DocumentFolder::open(&scratch.0, scratch.0.join("Letter.claudia")).unwrap();
    let folder = folder.of_document(NewDocument::draw().id);
    let mut store = MemoryStore::default();
    store.append(sealed(&steps_of_a_peer(&[])).remove(0)).unwrap();
    let opened = DocumentHost::open_sealed(folder, &Settings::default(), None, |_| Ok(store));
    assert!(matches!(opened, Err(Error::OtherDocument)));
}

/// What it sends after it closed would count for no device.
#[test]
fn a_connection_that_closed_brings_no_openings() {
    let another = Another::made();
    let scratch = Scratch::new("closed-openings");
    let mut host = another.host(&scratch);
    let mut channels = ConnectionChannels::default();
    let (closed, ..) = host.attach_connection(ToPeer::SOME, NOW);
    let mut bring = |connection| {
        let records = vec![another.record.clone()];
        channels.serve(&mut host, ConnectionRequest::Openings { connection, records });
        host.opening_records(&[another.record.id]).unwrap().len()
    };
    assert_eq!(bring(Some(closed)), 0);
    assert_eq!(bring(None), 1);
}

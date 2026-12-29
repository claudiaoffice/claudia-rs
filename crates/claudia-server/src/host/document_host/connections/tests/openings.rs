//! A sealed document between devices (D3274): what a locked one takes from a device nobody vouches for, which step goes first, and the key
//! that a new document's id is made from.

use std::sync::Arc;

use claudia_core::replication::Primitives;
use claudia_core::storage::{Keeper, SealedOpening, Seals};
use claudia_encrypt::{DeviceId, OpeningKey};

use super::*;
use crate::Error;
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

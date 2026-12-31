//! A sealed document between devices (D3274): what a locked one takes from a device nobody vouches for, which step goes first, and the key
//! that a new document's id is made from.

use std::sync::Arc;

use claudia_core::replication::{Branch, DotRange, Primitives};
use claudia_core::storage::{DroppedForGood, Keeper, SealedLock, SealedOpening, Seals};
use claudia_encrypt::{DeviceId, OpeningKey};

use super::*;
use crate::Error;
use crate::host::connections::{ConnectionChannels, ConnectionRequest};
use crate::host::{PeerPlace, PeopleBytes, Sealing, ToPeer};
use crate::program::DocumentId;
use crate::sealed_document::{DEVICE, NewDocument, nothing_but_a_paragraph, seals};
use crate::signed_in::{add_people, founder, founders_part};

/// What seals in one more opening of Ana's of the document `id`, to which `records` are known, and the opening.
fn another_opening(id: DocumentId, records: &[SealedOpening]) -> (OpeningId, Arc<dyn Seals>) {
    let key = Arc::new(OpeningKey::draw().unwrap());
    let seals = seals(&key, &founder(id).holder(), &founders_part(id), records);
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

/// As for a step; and the good one behind it in the same frame counts.
#[test]
fn bytes_that_are_no_lock_entry_are_passed_over_in_a_sealed_document() {
    let another = Another::made();
    let scratch = Scratch::new("no-lock-entry");
    let mut host = another.host(&scratch);
    let (connection, ..) = host.attach_connection(ToPeer::SOME, NOW);
    host.take_openings(Some(connection), vec![another.record.clone()], NOW);
    host.receive(Some(connection), &another.step, NOW).unwrap();
    let [first, second] = &another.claims;
    let none = SealedLock {
        bytes: Vec::new(),
        ..second.clone()
    };
    host.receive_locks(Some(connection), &locks(&[&none, first]), NOW)
        .unwrap();
    let have = host.have();
    assert!(have.locks.contains(first.id) && !have.locks.contains(second.id));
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

/// A device connected to `host`, caught up.
fn connected(host: &mut DocumentHost<MemoryStore>, device: u8) -> ConnectionKey {
    let to = ToPeer {
        device: DeviceId([device; 32]),
        replaces_one: false,
    };
    let (connection, have, _) = host.attach_connection(to, NOW);
    host.catch_up(connection, &have, 0).unwrap();
    host.caught_up_received(connection, NOW);
    connection
}

/// What somebody made with the document's keys who says to be Ana and can't sign as she does: the record of their opening, and `count` steps.
fn pretends(id: DocumentId, whole: &MemoryStore, count: usize) -> (SealedOpening, Vec<SealedStep>) {
    let checks = Sealing::new(id.creating_step(), DEVICE).checks();
    let (keeper, _) = Keeper::open_checked(whole.clone(), checks).unwrap();
    let key = Arc::new(OpeningKey::draw().unwrap());
    let who = crate::host::SlotHolder {
        signing: Arc::new(claudia_encrypt::SigningKeyPair::draw().unwrap()),
        ..founder(id).holder()
    };
    let seals = seals(&key, &who, &founders_part(id), &keeper.openings().unwrap());
    let opening = OpeningId::from_bytes(key.id());
    let mut replica = Replica::unlock_sealed(opening, keeper, Some(seals), &AllowAll).unwrap();
    for _ in 0..count {
        replica.make(who.user, 0, typing("junk"), &AllowAll).unwrap();
    }
    let steps = replica
        .store()
        .missing_from(&claudia_core::replication::VersionVector::default());
    let steps = steps.unwrap().into_iter().filter(|step| step.id.opening == opening);
    let record = replica.store().opening(opening).unwrap().unwrap();
    (record, steps.collect())
}

/// `written`, whole.
fn whole(count: usize) -> (DocumentId, Vec<SealedStep>, MemoryStore) {
    let (id, steps, mut store) = written(count);
    for step in &steps {
        store.append(step.clone()).unwrap();
    }
    (id, steps, store)
}

/// Must not break: E18.9. The key risk of a relay where nobody is signed in: what a stranger wrote in Ana's name comes with her own text. As she signs in it goes for good, the
/// rest stays, and no device sends it again.
#[test]
fn must_not_break_what_nobody_of_the_document_wrote_goes_as_ana_signs_in_and_never_comes_back() {
    let (id, steps, store) = whole(3);
    let (record, junk) = pretends(id, &store, 4);
    let scratch = Scratch::new("nobodys");
    let sealing = || Sealing::new(id.creating_step(), DEVICE);
    let mut host = sealed_host(&scratch, id, sealing(), store);
    let (stranger, slow) = (connected(&mut host, 8), connected(&mut host, 9));
    let theirs = Have {
        steps: junk.iter().chain(&steps).map(|step| step.id).collect(),
        ..Have::default()
    };
    host.keep_first_have(stranger, theirs);
    host.take_openings(Some(stranger), vec![record.clone()], NOW);
    for step in &junk {
        host.receive(Some(stranger), step, NOW).unwrap();
    }
    assert_eq!(host.keeper().number_kept(), steps.len() + 4, "nobody can tell yet");
    // Of the meeting that brought it, how many steps were here is kept.
    let mut met = host.met.clone();
    met.unjudged[0].kept_since += 4;
    met.together_once = Some(steps.len() + 1);
    host.keep_met(met).unwrap();
    // One that is being caught up has got everything.
    host.catch_up(slow, &Have::default(), 0).unwrap();
    assert_eq!(host.connections.attached[&slow].offered, steps.len() + 4);

    host.sign_in(founder(id).holder(), NOW).unwrap();
    let check = |host: &mut DocumentHost<MemoryStore>| {
        assert_eq!(host.keeper().number_kept(), steps.len());
        assert_eq!(host.have().steps.last(record.id), 0);
        assert_eq!(host.people_have().unwrap().dropped_openings, [record.id]);
        host.take_openings(Some(stranger), vec![record.clone()], NOW);
        host.receive(Some(stranger), &junk[0], NOW).unwrap();
        assert_eq!(host.keeper().number_kept(), steps.len());
        assert_eq!(host.opening_records(&[record.id]).unwrap(), []);
    };
    check(&mut host);
    assert_eq!(host.connections.attached[&slow].offered, steps.len());
    assert_eq!(
        host.replica().unwrap().history().buffered(),
        0,
        "and nothing waits for it"
    );
    let store = host.store().clone();
    drop(host);
    let mut again = sealed_host(&scratch, id, sealing(), store);
    connected(&mut again, 8);
    check(&mut again);
}

/// How many steps were here as something happened is counted again, without those dropped.
#[test]
fn of_what_was_here_at_a_meeting_the_steps_dropped_count_no_more() {
    let (id, steps, store) = whole(3);
    let (record, junk) = pretends(id, &store, 4);
    let scratch = Scratch::new("counted-again");
    let mut host = sealed_host(&scratch, id, Sealing::new(id.creating_step(), DEVICE), store);
    let from = connected(&mut host, 8);
    let theirs = Have {
        steps: junk.iter().chain(&steps).map(|step| step.id).collect(),
        ..Have::default()
    };
    host.keep_first_have(from, theirs);
    host.take_openings(Some(from), vec![record.clone()], NOW);
    for step in &junk {
        host.receive(Some(from), step, NOW).unwrap();
    }
    let mut met = host.met.clone();
    met.unjudged[0].kept_before = steps.len() - 1;
    met.unjudged[0].kept_since = steps.len() + 3;
    met.together_once = Some(steps.len() + 4);
    host.keep_met(met).unwrap();
    host.drop_for_good(&[DroppedForGood::Opening(record.id)]);
    let meeting = &host.met.unjudged[0];
    assert_eq!(
        (meeting.kept_before, meeting.kept_since),
        (steps.len() - 1, steps.len())
    );
    assert_eq!(host.met.together_once, Some(steps.len()));
}

/// The document's first step is never dropped, whatever its opening's record says: nothing would be left.
#[test]
fn the_opening_that_created_the_document_is_never_dropped() {
    let (id, steps, store) = whole(2);
    let scratch = Scratch::new("creating-stays");
    let mut host = sealed_host(&scratch, id, Sealing::new(id.creating_step(), DEVICE), store);
    host.sign_in(founder(id).holder(), NOW).unwrap();
    let reading = host.signed_in().unwrap().reading.as_ref().unwrap();
    reading.openers.is_nobodys(id.creating_step().opening);
    host.drop_what_never_counts(None, &mut PeopleBytes::default());
    assert_eq!(host.keeper().number_kept(), steps.len());
}

/// A device that dropped something for good says so, and is not sent it: not by one where nobody is signed in either.
#[test]
fn what_another_device_dropped_for_good_is_not_sent_to_it_and_stays_here() {
    let (id, steps, store) = whole(2);
    let (record, junk) = pretends(id, &store, 2);
    let scratch = Scratch::new("they-dropped");
    let mut host = sealed_host(&scratch, id, Sealing::new(id.creating_step(), DEVICE), store);
    let from = connected(&mut host, 8);
    host.take_openings(Some(from), vec![record.clone()], NOW);
    for step in &junk {
        host.receive(Some(from), step, NOW).unwrap();
    }
    let to = connected(&mut host, 9);
    let theirs = crate::host::PeopleHave {
        dropped_openings: vec![record.id],
        ..host.people_have().unwrap()
    };
    host.lacking_people(to, &theirs).unwrap();
    let part = host.catch_up(to, &Have::default(), 0).unwrap();
    assert_eq!(part, CatchUpPart::LastSteps(steps.clone()));
    let locks = host.with_what_it_drops(to, Have::default()).locks;
    assert_eq!(locks.last(record.id), u64::MAX);
    assert_eq!(
        host.keeper().number_kept(),
        steps.len() + 2,
        "their word drops nothing here"
    );
}

/// While Ana is signed in, what is nobody's is never kept at all; and one whose record somebody changed says nothing of the opening.
#[test]
fn while_somebody_is_signed_in_what_is_nobodys_is_not_kept() {
    let (id, steps, store) = whole(1);
    let (record, _) = pretends(id, &store, 1);
    let (opening, seals) = another_opening(id, &store.openings().unwrap());
    let anas = seals.opening_record().unwrap();
    let scratch = Scratch::new("never-kept");
    let mut host = sealed_host(&scratch, id, Sealing::new(id.creating_step(), DEVICE), store);
    let from = connected(&mut host, 8);
    host.sign_in(founder(id).holder(), NOW).unwrap();
    let mut changed = anas.clone();
    changed.bytes[150] ^= 1;
    host.take_openings(Some(from), vec![record.clone(), changed], NOW);
    assert_eq!(host.opening_records(&[record.id, opening]).unwrap(), []);
    assert_eq!(host.people_have().unwrap().dropped_openings, [record.id]);
    host.take_openings(Some(from), vec![anas.clone()], NOW);
    assert_eq!(host.opening_records(&[opening]).unwrap(), [anas]);
    assert_eq!(host.keeper().number_kept(), steps.len());
}

/// Must not break: E18.9. A stranger makes up openings of epochs nobody began: a locked device keeps none. An honest one whose epoch is still on its way is asked for as that
/// comes.
#[test]
fn must_not_break_an_opening_is_kept_only_once_the_record_of_its_epoch_is_here() {
    let (id, steps, store) = whole(1);
    let mut without_people = MemoryStore::default();
    let records = store.openings().unwrap();
    without_people
        .add_opening(
            records
                .iter()
                .find(|record| record.id == steps[0].id.opening)
                .unwrap()
                .clone(),
        )
        .unwrap();
    without_people.append(steps[0].clone()).unwrap();
    let scratch = Scratch::new("epoch-first");
    let mut host = sealed_host(&scratch, id, Sealing::new(id.creating_step(), DEVICE), without_people);
    let from = connected(&mut host, 8);
    let late: Vec<SealedOpening> = records
        .into_iter()
        .filter(|record| record.id != steps[0].id.opening)
        .collect();
    // Of these epochs nobody signed anything: they are not waited for.
    let made_up = (0..=255_u8).map(|number| {
        let mut made_up = late[0].clone();
        made_up.bytes[25..57].fill(number);
        made_up
    });
    host.take_openings(Some(from), made_up.collect(), NOW);
    host.take_openings(Some(from), late.clone(), NOW);
    assert_eq!(host.opening_records(&[late[0].id]).unwrap(), []);
    let to = ToPeer {
        device: DeviceId([9; 32]),
        replaces_one: false,
    };
    let (not_yet, ..) = host.attach_connection(to, NOW);
    host.take_openings(Some(not_yet), late.clone(), NOW);
    let asks = |output: &HostOutput| {
        let asked = output.connections.iter();
        asked
            .filter(|(_, event)| matches!(event, ConnectionEvent::AskAnew(_)))
            .count()
    };
    let mut people = founder(id).people.clone();
    let epoch = crate::sealed::epoch_of(&late[0].bytes).unwrap();
    let begins = |record: &Vec<u8>| crate::sealed::read_people_record(record).unwrap().id == epoch;
    let (begins, others): (Vec<_>, Vec<_>) = std::mem::take(&mut people.records).into_iter().partition(begins);
    let of = |records| PeopleBytes {
        records,
        ..PeopleBytes::default()
    };
    assert_eq!(asks(&host.take_people(Some(from), of(others), NOW).unwrap()), 0);
    assert_eq!(asks(&host.take_people(Some(from), of(begins), NOW).unwrap()), 1);
    assert_eq!(asks(&host.caught_up_received(not_yet, NOW)), 1, "once it is caught up");
    host.take_openings(Some(from), late.clone(), NOW);
    assert_eq!(host.opening_records(&[late[0].id]).unwrap(), late);
}

/// A people record made once the document is there, which says for which epochs it is sealed, as all do but those a document is founded with: Ana invites Ben.
fn made_later(host: &mut DocumentHost<MemoryStore>, id: DocumentId) -> Vec<u8> {
    let ben = crate::host::Invitee::New {
        name: "Ben".to_owned(),
        role: claudia_core::people::Role::Editor,
    };
    let (name, first) = host.may_invite(&ben).unwrap();
    let cost = claudia_encrypt::PasswordCost::cheap();
    let (_, made) = crate::sign_in::invitations::invitation(id, first, &name, cost).unwrap();
    host.invite(&ben, made, NOW).unwrap();
    host.kept_people().unwrap().records.pop().unwrap().bytes
}

/// A people record that can never count goes too, is passed on to nobody, and is told as here, so that it isn't sent again. So does one of a record that is here in other bytes.
#[test]
fn a_people_record_that_can_never_count_is_dropped_and_not_passed_on() {
    let (id, _, store) = whole(1);
    let scratch = Scratch::new("people-junk");
    let mut host = sealed_host(&scratch, id, Sealing::new(id.creating_step(), DEVICE), store);
    let (from, to) = (connected(&mut host, 8), connected(&mut host, 9));
    let have = host.people_have().unwrap();
    host.lacking_people(to, &have).unwrap();
    host.sign_in(founder(id).holder(), NOW).unwrap();
    let mut broken = made_later(&mut host, id);
    if let Some(last) = broken.last_mut() {
        *last ^= 1;
    }
    let junk = PeopleBytes {
        records: vec![broken.clone()],
        ..PeopleBytes::default()
    };
    let before = host.kept_people().unwrap();
    let output = host.take_people(Some(from), junk, NOW).unwrap();
    assert!(
        !output
            .connections
            .iter()
            .any(|(_, event)| matches!(event, ConnectionEvent::People(_)))
    );
    assert_eq!(host.kept_people().unwrap(), before);
    let hash = claudia_core::storage::SealedRecordHash(claudia_encrypt::sha256(&broken));
    assert!(host.people_have().unwrap().records.contains(&hash));
}

/// Must not break: E18.9. While Ana is signed in, a stranger could make her file longer without end with what is dropped at once. But an honest device where
/// nobody is signed in passes such things on without knowing: what may count is still taken from it.
#[test]
fn must_not_break_a_device_that_brought_too_much_junk_still_brings_what_may_count() {
    let (id, _, store) = whole(1);
    let scratch = Scratch::new("junk-share");
    let mut host = sealed_host(&scratch, id, Sealing::new(id.creating_step(), DEVICE), store.clone());
    let from = connected(&mut host, 8);
    host.sign_in(founder(id).holder(), NOW).unwrap();
    // Each opening is nobody's: only so many are remembered.
    let nobodys: Vec<SealedOpening> = (0..3).map(|_| pretends(id, &store, 1).0).collect();
    host.new_openings.fill_junk(DeviceId([8; 32]), 1);
    host.take_openings(Some(from), nobodys, NOW);
    assert_eq!(host.people_have().unwrap().dropped_openings.len(), 1);
    // Of people records only those that would be dropped at once are refused, and none while nobody can tell.
    let honest = made_later(&mut host, id);
    let mut broken = honest.clone();
    if let Some(last) = broken.last_mut() {
        *last ^= 1;
    }
    let later = b"\xffof a later version".to_vec();
    let records = vec![broken, later.clone()];
    assert_eq!(host.records_taken(from, records.clone()), [later]);
    host.lock(NOW);
    assert_eq!(host.records_taken(from, records.clone()), records);
}

/// Checking a signature takes long: a device that goes on sending forged ones is not listened to any more, until it connects anew.
#[test]
fn a_connection_that_brings_forged_presence_is_not_listened_to_for_long() {
    let (id, _, store) = whole(1);
    let scratch = Scratch::new("forged");
    let mut host = sealed_host(&scratch, id, Sealing::new(id.creating_step(), DEVICE), store.clone());
    let (stranger, honest) = (connected(&mut host, 8), connected(&mut host, 9));
    // Ana's other device, seen from here.
    let there = Scratch::new("forged-there");
    let mut anas = sealed_host(&there, id, Sealing::new(id.creating_step(), DEVICE), store);
    anas.sign_in(founder(id).holder(), NOW).unwrap();
    let to_here = connected(&mut anas, 7);
    let mut presence = anas.subscribe_places(to_here, NOW);
    let presence = presence.remove(0);
    let forged = |number| {
        let PeerPlace::Presence { opening, body, .. } = presence.clone() else {
            panic!("a presence");
        };
        PeerPlace::Presence { opening, number, body }
    };
    let is_kept = |host: &mut DocumentHost<MemoryStore>, from, place: &PeerPlace| {
        host.peer_place(from, place, NOW);
        let connection = connected(host, 10);
        host.subscribe_places(connection, NOW).contains(place)
    };
    for number in 100..163 {
        assert!(!is_kept(&mut host, stranger, &forged(number)));
    }
    let mut also = forged(163);
    let PeerPlace::Presence { body, .. } = &mut also else {
        panic!("a presence");
    };
    body.clear();
    assert!(!is_kept(&mut host, stranger, &also));
    assert!(!is_kept(&mut host, stranger, &presence), "not listened to any more");
    assert!(is_kept(&mut host, honest, &presence));
}

/// Where nobody is signed in, a presence goes on to other devices without being read. As Ana signs in, one that somebody made in her name is told
/// apart from that of her other device.
#[test]
fn a_presence_made_in_anas_name_is_forgotten_as_she_signs_in() {
    let (id, _, store) = whole(1);
    let sealing = || Sealing::new(id.creating_step(), DEVICE);
    let presence_of = |name: &str, who| {
        let there = Scratch::new(name);
        let mut host = sealed_host(&there, id, sealing(), store.clone());
        host.sign_in(who, NOW).unwrap();
        let to_here = connected(&mut host, 7);
        host.subscribe_places(to_here, NOW).remove(0)
    };
    let ana = || founder(id).holder();
    let pretender = crate::host::SlotHolder {
        signing: Arc::new(claudia_encrypt::SigningKeyPair::draw().unwrap()),
        ..ana()
    };
    let hers = presence_of("presence-hers", ana());
    let made_up = presence_of("presence-made-up", pretender);

    let scratch = Scratch::new("presence-here");
    let mut host = sealed_host(&scratch, id, sealing(), store.clone());
    let from = connected(&mut host, 8);
    for place in [&hers, &made_up] {
        host.peer_place(from, place, NOW);
    }
    let known = |host: &mut DocumentHost<MemoryStore>| {
        let connection = connected(host, 9);
        let places = host.subscribe_places(connection, NOW);
        [&hers, &made_up].map(|place| places.contains(place))
    };
    assert_eq!(known(&mut host), [true, true]);
    host.sign_in(ana(), NOW).unwrap();
    assert_eq!(known(&mut host), [true, false]);
}

/// Claudia is killed as something was dropped: what it kept beside the file names a step that is gone. That is no older file put back, and unfinished typing stays.
#[test]
fn what_was_dropped_as_claudia_was_killed_is_no_file_that_went_back_in_time() {
    let (id, _, store) = whole(1);
    let (record, junk) = pretends(id, &store, 1);
    let scratch = Scratch::new("dropped-killed");
    let sealing = || Sealing::new(id.creating_step(), DEVICE);
    let mut host = sealed_host(&scratch, id, sealing(), store);
    let from = connected(&mut host, 8);
    host.take_openings(Some(from), vec![record], NOW);
    host.receive(Some(from), &junk[0], NOW).unwrap();
    host.sign_in(founder(id).holder(), NOW).unwrap();
    let last = crate::program::LastEntries {
        step: junk[0].id,
        lock: None,
    };
    host.folder.keep_last_entries(last).unwrap();
    let store = host.store().clone();
    drop(host);
    let again = sealed_host(&scratch, id, sealing(), store);
    assert!(!again.met.came_as_a_file);
}

/// Ana's own device begins an epoch: an opening of it is taken, though its record came from nowhere else.
#[test]
fn an_epoch_begun_here_is_known_as_here() {
    let (id, _, store) = whole(1);
    let scratch = Scratch::new("begun-here");
    let mut host = sealed_host(&scratch, id, Sealing::new(id.creating_step(), DEVICE), store);
    host.sign_in(founder(id).holder(), NOW).unwrap();
    assert!(!host.is_people_record_here(claudia_core::storage::PeopleRecordId([9; 32])));
    let made = made_later(&mut host, id);
    let id = crate::sealed::read_people_record(&made).unwrap().id;
    assert!(host.is_people_record_here(id));
}

/// Anybody connected can bring lines with keys that nothing names. As Ana signs in the oldest of them go, and none that a record names.
#[test]
fn of_lines_that_no_record_names_only_so_many_stay_as_somebody_signs_in() {
    let (id, _, store) = whole(1);
    let named = store.people().unwrap().epoch_keys;
    let scratch = Scratch::new("unnamed-lines");
    let mut host = sealed_host(&scratch, id, Sealing::new(id.creating_step(), DEVICE), store);
    let line = |number: u16| [&number.to_be_bytes()[..], b"a line"].concat();
    let lines = PeopleBytes {
        epoch_keys: (0..300).map(line).collect(),
        ..PeopleBytes::default()
    };
    host.take_people(None, lines, NOW).unwrap();
    host.sign_in(founder(id).holder(), NOW).unwrap();
    let kept: Vec<Vec<u8>> = host
        .kept_people()
        .unwrap()
        .epoch_keys
        .into_iter()
        .map(|line| line.bytes)
        .collect();
    let stay = named.into_iter().map(|line| line.bytes).chain((44..300).map(line));
    assert_eq!(kept, stay.collect::<Vec<_>>());
    // One that is gone is asked for, should a record name it after all.
    let part = host.signed_in().unwrap().part.as_ref().unwrap();
    let is_here = |number| part.has_line(crate::sealed::hash_of_line(&line(number)));
    assert_eq!([0, 43, 44, 299].map(is_here), [false, false, true, true]);
}

/// They count by their bytes too: of six of a megabyte, the last four stay.
#[test]
fn of_long_lines_that_no_record_names_fewer_stay_as_somebody_signs_in() {
    let (id, _, store) = whole(1);
    let named = store.people().unwrap().epoch_keys.len();
    let scratch = Scratch::new("long-unnamed-lines");
    let mut host = sealed_host(&scratch, id, Sealing::new(id.creating_step(), DEVICE), store);
    let lines: Vec<Vec<u8>> = (0..6).map(|number| vec![number; 1024 * 1024]).collect();
    for line in &lines {
        let people = PeopleBytes {
            epoch_keys: vec![line.clone()],
            ..PeopleBytes::default()
        };
        host.take_people(None, people, NOW).unwrap();
    }
    host.sign_in(founder(id).holder(), NOW).unwrap();
    let kept = host.kept_people().unwrap().epoch_keys.into_iter().skip(named);
    assert!(kept.map(|line| line.bytes).eq(lines[2..].iter().cloned()));
}

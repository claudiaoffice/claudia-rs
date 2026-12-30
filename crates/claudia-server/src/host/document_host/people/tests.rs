use claudia_core::replication::VersionVector;
use claudia_core::storage::{DroppedKeySlot, KeySlotHash, MemoryStore, SealedKeySlot};

use super::*;
use crate::host::HostNow;
use crate::program::{DocumentFolder, Settings};

/// A document host on a store in memory; its folder is deleted at once, as nothing here reads it.
fn locked(test: &str) -> DocumentHost<MemoryStore> {
    let folder = std::env::temp_dir()
        .join("claudia-server-tests")
        .join(format!("{}-people-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let opened = DocumentFolder::open(&folder, folder.join("Letter.claudia")).unwrap();
    let host = DocumentHost::open(opened, &Settings::default(), |_| Ok(MemoryStore::default())).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    host
}

/// As [`locked`], with Ana signed in.
fn host(test: &str) -> DocumentHost<MemoryStore> {
    let mut host = locked(test);
    let (ana, people) = (crate::signed_in::author_called("Ana"), crate::signed_in::only("Ana"));
    host.unlock(ana, people, HostNow { wall_seconds: 0 }).unwrap();
    host
}

fn records(bytes: &[&[u8]]) -> PeopleBytes {
    PeopleBytes {
        records: bytes.iter().map(|bytes| bytes.to_vec()).collect(),
        ..PeopleBytes::default()
    }
}

fn slots(bytes: &[&[u8]]) -> PeopleBytes {
    PeopleBytes {
        key_slots: records(bytes).records,
        ..PeopleBytes::default()
    }
}

/// Takes `people` in at `host`, and returns what goes to its connections.
fn take(
    host: &mut DocumentHost<MemoryStore>,
    from: Option<ConnectionKey>,
    people: PeopleBytes,
) -> Result<Vec<(ConnectionKey, ConnectionEvent)>, StepRefusal> {
    let taken = host.take_people(from, people, HostNow { wall_seconds: 0 });
    taken.map(|output| output.connections)
}

/// A connection attached to `host` that was sent the people records and key slots it lacks.
fn subscribed(host: &mut DocumentHost<MemoryStore>) -> ConnectionKey {
    let (connection, ..) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    host.lacking_people(connection, &PeopleHave::default()).unwrap();
    connection
}

#[test]
fn what_is_new_goes_once_to_every_other_connection_that_was_sent_the_rest() {
    let mut host = host("news");
    let (bringer, other) = (subscribed(&mut host), subscribed(&mut host));
    let (not_yet, ..) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
    let ana = records(&[b"Ana"]);
    let passed_on = take(&mut host, Some(bringer), ana.clone()).unwrap();
    assert_eq!(passed_on, [(other, ConnectionEvent::People(ana.clone()))]);
    assert_eq!(take(&mut host, Some(other), ana.clone()).unwrap(), [], "no news");
    let mut more = ana.clone();
    more.records.push(b"Ben".to_vec());
    more.key_slots.push(b"slot".to_vec());
    let news = PeopleBytes {
        records: vec![b"Ben".to_vec()],
        key_slots: vec![b"slot".to_vec()],
        ..PeopleBytes::default()
    };
    let made_here = take(&mut host, None, more.clone()).unwrap();
    let event = ConnectionEvent::People(news);
    assert_eq!(made_here, [(bringer, event.clone()), (other, event)]);
    assert_eq!(host.lacking_people(not_yet, &PeopleHave::default()).unwrap(), [more]);
}

/// Else a locked device that has not heard of it would bring it back again and again (D3203).
#[test]
fn a_dropped_slot_is_not_taken_in_again_nor_asked_for() {
    let mut host = host("dropped");
    let connection = subscribed(&mut host);
    let hash = KeySlotHash(claudia_encrypt::sha256(b"used code"));
    host.keeper_mut()
        .drop_key_slots(&[DroppedKeySlot { hash, code: None }])
        .unwrap();
    assert_eq!(take(&mut host, Some(connection), slots(&[b"used code"])).unwrap(), []);
    assert_eq!(host.people_have().unwrap().key_slots, [hash]);
}

#[test]
fn a_record_or_slot_over_the_limit_is_refused_with_all_that_came_with_it() {
    let mut host = host("limits");
    let slot_of = |bytes: usize| slots(&[&vec![1; bytes]]);
    let record_of = |bytes: usize| records(&[&vec![1; bytes]]);
    assert!(take(&mut host, None, slot_of(4096)).is_ok());
    assert!(take(&mut host, None, record_of(4 * 1024 * 1024)).is_ok());
    let before = host.people_have().unwrap();
    for mut over in [slot_of(4097), record_of(4 * 1024 * 1024 + 1)] {
        over.records.insert(0, b"Ana".to_vec());
        assert_eq!(take(&mut host, None, over), Err(StepRefusal::Limit));
    }
    assert_eq!(host.people_have().unwrap(), before);
}

/// Whoever is connected can send slots, and a locked device can't tell junk from others.
#[test]
fn a_slot_more_than_a_device_keeps_is_passed_over_and_records_go_on() {
    let mut host = host("too-many");
    let connection = subscribed(&mut host);
    let bytes: Vec<[u8; 4]> = (0..1025_u32).map(u32::to_be_bytes).collect();
    let bytes: Vec<&[u8]> = bytes.iter().map(<[u8; 4]>::as_slice).collect();
    take(&mut host, Some(connection), slots(&bytes[..1000])).unwrap();
    take(&mut host, Some(connection), slots(&bytes)).unwrap();
    assert_eq!(host.people_have().unwrap().key_slots.len(), KEY_SLOTS_LIMIT);
    take(&mut host, Some(connection), records(&[b"Ana"])).unwrap();
    assert_eq!(host.people_have().unwrap().records.len(), 1);
    take(&mut host, None, slots(&[b"an invitation made here"])).unwrap();
    assert_eq!(host.people_have().unwrap().key_slots.len(), KEY_SLOTS_LIMIT + 1);
    assert_eq!(host.have().steps, VersionVector::default());
}

#[test]
fn a_slot_is_named_by_the_hash_of_its_bytes() {
    let mut host = host("hash");
    take(&mut host, None, slots(&[b"abc"])).unwrap();
    let kept = SealedKeySlot {
        hash: KeySlotHash(claudia_encrypt::sha256(b"abc")),
        bytes: b"abc".to_vec(),
    };
    assert_eq!(host.replica().unwrap().store().people().unwrap().key_slots, [kept]);
}

/// Else every connection would break at the frame limit of 5 MiB (D3163).
#[test]
fn large_news_goes_out_in_parts() {
    let mut host = host("large-news");
    let connection = subscribed(&mut host);
    let large = [vec![1; 3 * 1024 * 1024], vec![2; 3 * 1024 * 1024]];
    let events = take(&mut host, None, records(&[&large[0], &large[1]])).unwrap();
    let expected = large.map(|record| (connection, ConnectionEvent::People(records(&[&record]))));
    assert_eq!(events, expected);
}

fn some_document() -> crate::program::DocumentId {
    crate::program::DocumentId::of_creating_step(claudia_core::replication::Dot {
        opening: claudia_core::replication::OpeningId::from_random(1),
        counter: 1,
    })
}

/// Whoever is connected can send records too; those a user of the document signed, and the slots these name, come in all the
/// same, or somebody could keep an invitation from ever reaching Ana's other device.
#[test]
fn what_a_user_signed_is_kept_whatever_else_somebody_sent() {
    let document = some_document();
    let founder = crate::signed_in::founder(document);
    let people = founder.people.clone();
    let mut host = locked("too-many-records");
    let connection = subscribed(&mut host);
    // Not the record that names her slot.
    let first = PeopleBytes {
        epoch_keys: people.epoch_keys.clone(),
        records: vec![people.records[0].clone(), people.records[2].clone()],
        key_slots: Vec::new(),
    };
    let signed_in = host.found(founder.holder(), first, HostNow { wall_seconds: 0 });
    assert!(signed_in.is_ok(), "{signed_in:?}");
    let junk: Vec<[u8; 4]> = (0..5000_u32).map(u32::to_be_bytes).collect();
    let junk: Vec<&[u8]> = junk.iter().map(<[u8; 4]>::as_slice).collect();
    take(&mut host, Some(connection), records(&junk)).unwrap();
    take(&mut host, Some(connection), slots(&junk[..2000])).unwrap();
    let have = host.people_have().unwrap();
    assert_eq!(
        (have.records.len(), have.key_slots.len()),
        (PEOPLE_RECORDS_LIMIT, KEY_SLOTS_LIMIT)
    );
    take(&mut host, Some(connection), people).unwrap();
    let have = host.people_have().unwrap();
    // Hers, and the unused ones beside it, which her own device makes.
    assert_eq!(
        (have.records.len(), have.key_slots.len()),
        (PEOPLE_RECORDS_LIMIT + 1, KEY_SLOTS_LIMIT + 8)
    );
    assert!(have.key_slots.contains(&founder.key_slot));
}

/// One user for each document and run of claudia (D3188).
#[test]
fn nobody_signs_in_beside_somebody_else() {
    let mut host = host("another");
    let ana = crate::host::SlotHolder {
        user: crate::signed_in::author_called("Ana"),
        ..crate::signed_in::founder(some_document()).holder()
    };
    let now = HostNow { wall_seconds: 0 };
    assert!(host.sign_in(ana.clone(), now).is_ok(), "in another window");
    let ben = crate::host::SlotHolder {
        user: crate::signed_in::author_called("Ben"),
        ..ana
    };
    let refused = host.sign_in(ben, now);
    assert!(
        matches!(&refused, Err(crate::Error::SignedInAsAnother(crate::UserName(name))) if name == "Ana"),
        "{refused:?}"
    );
}

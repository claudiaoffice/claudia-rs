//! People records and key slots through a replica to its store (D3203): kept as given, once each, and a dropped slot never again.

use std::collections::BTreeMap;

use claudia_core::replication::{OpeningId, Replica};
use claudia_core::storage::{
    DroppedKeySlot, KeptPeople, KeySlotHash, SealedKeySlot, SealedPeopleRecord, SealedRecordHash, Store,
};

fn record(id: u8) -> SealedPeopleRecord {
    SealedPeopleRecord {
        hash: SealedRecordHash([id; 32]),
        bytes: vec![id],
    }
}

fn key_slot(hash: u8) -> SealedKeySlot {
    SealedKeySlot {
        hash: KeySlotHash([hash; 32]),
        bytes: vec![hash],
    }
}

#[test]
fn a_replica_keeps_people_records_and_key_slots_once_each_and_a_dropped_slot_never_again() {
    let mut replica = Replica::new(OpeningId::from_random(1));
    let Ok(nobody) = replica.store().people();
    assert_eq!(nobody, KeptPeople::default());
    assert_eq!(replica.keeper_mut().add_people_record(record(9)), Ok(true));
    assert_eq!(replica.keeper_mut().add_people_record(record(2)), Ok(true));
    assert_eq!(replica.keeper_mut().add_people_record(record(9)), Ok(false));
    let dropped = DroppedKeySlot {
        hash: KeySlotHash([5; 32]),
        code: None,
    };
    for hash in [7, 3, 5] {
        assert_eq!(replica.keeper_mut().add_key_slot(key_slot(hash)), Ok(true));
    }
    assert_eq!(replica.keeper_mut().add_key_slot(key_slot(3)), Ok(false));
    assert_eq!(replica.keeper_mut().drop_key_slots(&[dropped]), Ok(()));
    assert_eq!(replica.keeper_mut().add_key_slot(key_slot(5)), Ok(false));
    let Ok(people) = replica.store().people();
    assert_eq!(
        people,
        KeptPeople {
            records: vec![record(9), record(2)],
            key_slots: vec![key_slot(3), key_slot(7)],
            dropped_key_slots: BTreeMap::from([(dropped.hash, None)]),
            ..KeptPeople::default()
        }
    );
}

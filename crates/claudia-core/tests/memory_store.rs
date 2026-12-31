//! What the store in memory forgets, and what it drops for good (D3360). The file store's tests hold it to the same
//! rules (`claudia-document-file`, `tests/json_lines_store/people.rs`), but don't run with the kernel's own.

use claudia_core::storage::{
    DROPPED_LIMIT, DroppedForGood, EpochKeysHash, KeySlotHash, MemoryStore, SealedEpochKeys, SealedKeySlot,
    SealedPeopleRecord, SealedRecordHash, Store, ToForget,
};

/// A hash that differs for each `number`.
fn hash(number: usize) -> [u8; 32] {
    let mut hash = [0; 32];
    hash[..8].copy_from_slice(&(number as u64).to_be_bytes());
    hash
}

fn record(number: usize) -> SealedPeopleRecord {
    SealedPeopleRecord {
        hash: SealedRecordHash(hash(number)),
        bytes: vec![1],
    }
}

fn dropped(numbers: std::ops::Range<usize>) -> Vec<DroppedForGood> {
    numbers
        .map(|number| DroppedForGood::PeopleRecord(record(number).hash))
        .collect()
}

#[test]
fn only_what_is_to_be_forgotten_is_forgotten() {
    let keys = |number| SealedEpochKeys {
        hash: EpochKeysHash(hash(number)),
        bytes: vec![1],
    };
    let slot = |number| SealedKeySlot {
        hash: KeySlotHash(hash(number)),
        bytes: vec![1],
    };
    let mut store = MemoryStore::default();
    for number in 0..3 {
        store.add_epoch_keys(keys(number)).unwrap();
        store.add_people_record(record(number)).unwrap();
        store.add_key_slot(slot(number)).unwrap();
    }
    let forgotten = ToForget {
        epoch_keys: vec![keys(0).hash],
        records: vec![record(1).hash],
        key_slots: vec![slot(2).hash],
    };
    store.forget_people(&forgotten).unwrap();
    let Ok(people) = store.people();
    assert_eq!(people.epoch_keys, [keys(1), keys(2)]);
    assert_eq!(people.records, [record(0), record(2)]);
    assert_eq!(people.key_slots, [slot(0), slot(1)]);
}

#[test]
fn a_record_dropped_for_good_goes_alone_is_named_once_and_never_comes_back() {
    let mut store = MemoryStore::default();
    for number in 0..3 {
        store.add_people_record(record(number)).unwrap();
    }
    let (first, second) = (dropped(0..1), dropped(1..2));
    store.drop_for_good(&[first[0], first[0]]).unwrap();
    store.drop_for_good(&[second[0], first[0]]).unwrap();
    assert_eq!(store.dropped(), Ok(dropped(0..2)));
    assert_eq!(store.add_people_record(record(0)), Ok(false));
    let Ok(people) = store.people();
    assert_eq!(people.records, [record(2)]);
}

#[test]
fn what_was_dropped_longest_ago_is_forgotten_once_there_is_too_much() {
    let half = DROPPED_LIMIT / 2;
    let mut store = MemoryStore::default();
    store.drop_for_good(&dropped(0..half)).unwrap();
    store.drop_for_good(&dropped(half..DROPPED_LIMIT)).unwrap();
    assert_eq!(
        store.dropped(),
        Ok(dropped(0..DROPPED_LIMIT)),
        "as many as are remembered"
    );
    store.drop_for_good(&dropped(DROPPED_LIMIT..DROPPED_LIMIT + 1)).unwrap();
    assert_eq!(store.dropped(), Ok(dropped(half..DROPPED_LIMIT + 1)));
    assert_eq!(store.add_people_record(record(0)), Ok(true), "it may come again");
}

#[test]
fn what_is_dropped_at_once_is_remembered_as_a_whole() {
    let many = dropped(0..DROPPED_LIMIT + 1);
    let mut store = MemoryStore::default();
    store.drop_for_good(&many).unwrap();
    assert_eq!(store.dropped(), Ok(many));
}

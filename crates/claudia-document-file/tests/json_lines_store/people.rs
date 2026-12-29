//! People records and key slots in the store (D3203): kept as they came, once each, and a dropped slot never again.

use claudia_core::storage::{KeptPeople, KeySlotHash, PeopleRecordId, SealedKeySlot, SealedPeopleRecord};
use claudia_document_file::read;

use super::*;

/// A people record whose id is `id` 32 times.
pub(crate) fn people_record(id: u8, bytes: &[u8]) -> SealedPeopleRecord {
    SealedPeopleRecord {
        id: PeopleRecordId([id; 32]),
        bytes: bytes.to_vec(),
    }
}

/// A key slot whose hash is `hash` 32 times.
pub(crate) fn key_slot(hash: u8) -> SealedKeySlot {
    SealedKeySlot {
        hash: KeySlotHash([hash; 32]),
        bytes: vec![1, 2, 3],
    }
}

/// Adds records and slots to `store`, some twice, and drops a slot: what it then holds.
fn with_people(store: &mut impl Store<Error: std::fmt::Debug>) -> KeptPeople {
    assert_eq!(store.people().unwrap(), KeptPeople::default());
    assert!(store.add_people_record(people_record(9, b"Ana")).unwrap());
    assert!(store.add_people_record(people_record(2, b"Ben")).unwrap());
    assert!(!store.add_people_record(people_record(9, b"Ana")).unwrap());
    for hash in [7, 3, 5] {
        assert!(store.add_key_slot(key_slot(hash)).unwrap());
    }
    assert!(!store.add_key_slot(key_slot(3)).unwrap());
    store
        .drop_key_slots(&[KeySlotHash([5; 32]), KeySlotHash([6; 32])])
        .unwrap();
    assert!(!store.add_key_slot(key_slot(5)).unwrap(), "dropped");
    assert!(!store.add_key_slot(key_slot(6)).unwrap(), "dropped before it came");
    let people = KeptPeople {
        records: vec![people_record(9, b"Ana"), people_record(2, b"Ben")],
        key_slots: vec![key_slot(3), key_slot(7)],
        dropped_key_slots: [5, 6].map(|hash| KeySlotHash([hash; 32])).into(),
    };
    assert_eq!(store.people().unwrap(), people);
    people
}

#[test]
fn the_store_in_memory_keeps_people_as_the_file_does() {
    with_people(&mut MemoryStore::default());
}

/// Must not break: E18.14. The key risk of dropping a slot: a used code or an old password goes on opening the file.
#[test]
fn must_not_break_a_dropped_slot_is_gone_from_the_file_at_the_next_opening_and_never_comes_back() {
    let folder = Folder::new("people");
    let mut store = folder.open();
    store.append(sealed(ANA, 1)).unwrap();
    let people = with_people(&mut store);
    drop(store);
    assert_eq!(read(&folder.file()).unwrap().people().unwrap(), people);
    let slot_lines = || {
        let file = std::fs::read_to_string(folder.file()).unwrap();
        file.lines()
            .filter(|line| line.starts_with("{\"t\":\"key-slot\""))
            .count()
    };
    assert_eq!(slot_lines(), 3);
    let mut store = folder.open();
    assert_eq!(slot_lines(), 2, "compacted, though the file is short");
    assert_eq!(store.people().unwrap(), people);
    assert!(!store.add_key_slot(key_slot(5)).unwrap());
    assert_eq!(store.step(dot(ANA, 1)).unwrap(), Some(sealed(ANA, 1)));
    let length = std::fs::metadata(folder.file()).unwrap().len();
    store.drop_key_slots(&[KeySlotHash([5; 32])]).unwrap();
    assert_eq!(std::fs::metadata(folder.file()).unwrap().len(), length, "said already");
}

/// Each line is right by itself, but no store writes them so.
#[test]
fn a_file_with_a_record_or_a_slot_twice_or_after_its_drop_is_refused() {
    let folder = Folder::new("people-twice");
    let mut store = folder.open();
    store.add_people_record(people_record(9, b"Ana")).unwrap();
    store.add_key_slot(key_slot(3)).unwrap();
    store.drop_key_slots(&[KeySlotHash([3; 32])]).unwrap();
    drop(store);
    let file = std::fs::read_to_string(folder.file()).unwrap();
    let [first, person, slot, dropped] = file.split_inclusive('\n').collect::<Vec<_>>()[..] else {
        panic!("four lines")
    };
    for (lines, reason) in [
        ([person, person], "a people record is kept twice"),
        ([slot, slot], "a key slot is kept twice"),
        ([dropped, slot], "a key slot is kept after it was dropped"),
    ] {
        std::fs::write(folder.file(), [first, lines[0], lines[1]].concat()).unwrap();
        let error = JsonLinesStore::open(folder.file(), folder.session()).unwrap_err();
        assert!(error.to_string().ends_with(reason), "{error}");
    }
}

/// A document's first step is found also when its people come before it, as in a first replica (D3203).
#[test]
fn the_first_step_is_found_after_people_records_and_slots() {
    let folder = Folder::new("people-first");
    let mut store = folder.open();
    with_people(&mut store);
    assert_eq!(claudia_document_file::document_in(&folder.file()).unwrap(), None);
    store.append(sealed(BEN, 1)).unwrap();
    assert_eq!(
        claudia_document_file::document_in(&folder.file()).unwrap(),
        Some(dot(ANA, 1))
    );
}

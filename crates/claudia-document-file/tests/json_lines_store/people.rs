//! People records and key slots in the store (D3203): kept as they came, once each, and a dropped slot never again.

use claudia_core::people::DocumentApp;
use claudia_core::storage::{
    CoverLine, DROPPED_LIMIT, DroppedForGood, DroppedKeySlot, EpochKeysHash, KeptPeople, KeySlotHash, SealedEpochKeys,
    SealedKeySlot, SealedOpening, SealedPeopleRecord, SealedRecordHash, SpentCode, ToForget, WhySpent,
};
use claudia_document_file::read;

use super::*;

/// A people record whose hash is `hash` 32 times.
pub(crate) fn people_record(hash: u8, bytes: &[u8]) -> SealedPeopleRecord {
    SealedPeopleRecord {
        hash: SealedRecordHash([hash; 32]),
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

/// The slot whose hash is `hash` 32 times, dropped; it was a used code's if `hash` is odd.
pub(crate) fn dropped_slot(hash: u8) -> DroppedKeySlot {
    let code = SpentCode {
        locator: [hash + 1; 32],
        why: WhySpent::Used,
    };
    DroppedKeySlot {
        hash: KeySlotHash([hash; 32]),
        code: (hash % 2 == 1).then_some(code),
    }
}

/// A line with an epoch's keys, whose hash is `hash` 32 times.
fn epoch_keys(hash: u8) -> SealedEpochKeys {
    SealedEpochKeys {
        hash: EpochKeysHash([hash; 32]),
        bytes: vec![hash],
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
    store.drop_key_slots(&[dropped_slot(5), dropped_slot(6)]).unwrap();
    assert!(!store.add_key_slot(key_slot(5)).unwrap(), "dropped");
    assert!(!store.add_key_slot(key_slot(6)).unwrap(), "dropped before it came");
    for hash in [4, 1, 2] {
        assert!(store.add_epoch_keys(epoch_keys(hash)).unwrap());
    }
    assert!(!store.add_epoch_keys(epoch_keys(1)).unwrap());
    // The same of a record and a slot.
    let (record, slot) = (people_record(4, b"Carol"), key_slot(9));
    store.add_people_record(record.clone()).unwrap();
    store.add_key_slot(slot.clone()).unwrap();
    let forgotten = ToForget {
        epoch_keys: vec![epoch_keys(4).hash, epoch_keys(8).hash],
        records: vec![record.hash],
        key_slots: vec![slot.hash],
    };
    store.forget_people(&forgotten).unwrap();
    assert!(store.add_epoch_keys(epoch_keys(4)).unwrap(), "it may come again");
    let people = KeptPeople {
        epoch_keys: vec![epoch_keys(1), epoch_keys(2), epoch_keys(4)],
        records: vec![people_record(9, b"Ana"), people_record(2, b"Ben")],
        key_slots: vec![key_slot(3), key_slot(7)],
        dropped_key_slots: [5, 6]
            .map(|hash| (dropped_slot(hash).hash, dropped_slot(hash).code))
            .into(),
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
    // One was forgotten, which goes the same way.
    assert_eq!(slot_lines(), 4);
    let mut store = folder.open();
    assert_eq!(slot_lines(), 2, "compacted, though the file is short");
    assert_eq!(store.people().unwrap(), people);
    assert!(!store.add_key_slot(key_slot(5)).unwrap());
    assert_eq!(store.step(dot(ANA, 1)).unwrap(), Some(sealed(ANA, 1)));
    let length = std::fs::metadata(folder.file()).unwrap().len();
    store.drop_key_slots(&[dropped_slot(5)]).unwrap();
    let nothing_here = ToForget {
        epoch_keys: vec![epoch_keys(8).hash],
        records: vec![people_record(8, b"nobody").hash],
        key_slots: vec![key_slot(8).hash],
    };
    store.forget_people(&nothing_here).unwrap();
    assert_eq!(std::fs::metadata(folder.file()).unwrap().len(), length, "said already");
}

/// Drops an opening and a record from `store`, which has two of each, and checks what stays.
fn drop_some(store: &mut impl Store<Error: std::fmt::Debug>) {
    let opening = |id, bytes: &[u8]| SealedOpening {
        id,
        bytes: bytes.to_vec(),
    };
    // Ben's come first, so that Ana's take other places once his are gone.
    for (id, counters) in [(BEN, 1..=1), (ANA, 1..=2)] {
        store.add_opening(opening(id, b"signed")).unwrap();
        for counter in counters {
            store.append(sealed(id, counter)).unwrap();
        }
        store.append_lock(lock(id, 1)).unwrap();
    }
    store.add_people_record(people_record(9, b"Ana")).unwrap();
    store.add_people_record(people_record(2, b"Ben")).unwrap();
    let ben = DroppedForGood::Opening(BEN);
    let his = DroppedForGood::PeopleRecord(SealedRecordHash([2; 32]));
    store.drop_for_good(&[ben, ben]).unwrap();
    assert_eq!(store.step(dot(ANA, 2)).unwrap(), Some(sealed(ANA, 2)), "at once");
    store.drop_for_good(&[his, ben]).unwrap();
    store.drop_for_good(&[his]).unwrap();
    assert_drops(store);
    assert!(
        !store.add_people_record(people_record(2, b"Ben")).unwrap(),
        "never again"
    );
}

/// What [`drop_some`] leaves in `store`.
fn assert_drops(store: &impl Store<Error: std::fmt::Debug>) {
    let his = DroppedForGood::PeopleRecord(SealedRecordHash([2; 32]));
    assert_eq!(store.dropped().unwrap(), [DroppedForGood::Opening(BEN), his]);
    let openings: Vec<_> = store.openings().unwrap().into_iter().map(|kept| kept.id).collect();
    assert_eq!(openings, [ANA]);
    let steps = store.missing_from(&VersionVector::default()).unwrap();
    assert_eq!(steps, [sealed(ANA, 1), sealed(ANA, 2)]);
    assert_eq!(store.step(dot(ANA, 2)).unwrap(), Some(sealed(ANA, 2)));
    assert_eq!(store.step(dot(BEN, 1)).unwrap(), None);
    assert_eq!(store.locks().unwrap(), [lock(ANA, 1)]);
    assert_eq!(store.people().unwrap().records, [people_record(9, b"Ana")]);
}

#[test]
fn what_is_dropped_for_good_goes_with_all_an_opening_made_and_never_comes_back() {
    drop_some(&mut MemoryStore::default());
    let folder = Folder::new("dropped");
    let mut store = folder.open();
    drop_some(&mut store);
    drop(store);
    let mut store = folder.open();
    let again = SealedOpening {
        id: BEN,
        bytes: b"signed".to_vec(),
    };
    let refusal = store.add_opening(again).unwrap_err().to_string();
    assert!(refusal.contains("an opening is kept after it was dropped"), "{refusal}");
    assert_drops(&store);
    assert_drops(&read(&folder.file()).unwrap());
}

/// Drops as many as are remembered in two halves, then a third half: `first`, the first of the first half, may come again.
fn fill(store: &mut impl Store<Error: std::fmt::Debug>, halves: &[Vec<DroppedForGood>; 3], first: &SealedPeopleRecord) {
    store.drop_for_good(&halves[0]).unwrap();
    store.drop_for_good(&halves[1]).unwrap();
    assert!(
        !store.add_people_record(first.clone()).unwrap(),
        "as many as are remembered"
    );
    store.drop_for_good(&halves[2]).unwrap();
    assert_eq!(store.dropped().unwrap(), halves[1..].concat());
    assert!(store.add_people_record(first.clone()).unwrap());
}

/// More than are remembered, dropped at once, are all remembered: a line is forgotten as a whole, and the last never is.
#[test]
fn what_is_dropped_at_once_is_remembered_as_a_whole() {
    let many: Vec<_> = (1..=DROPPED_LIMIT as u128 + 1)
        .map(|number| DroppedForGood::Opening(OpeningId::from_random(number)))
        .collect();
    let mut memory = MemoryStore::default();
    memory.drop_for_good(&many).unwrap();
    assert_eq!(memory.dropped(), Ok(many.clone()));
    let folder = Folder::new("dropped-at-once");
    let mut file = folder.open();
    file.drop_for_good(&many).unwrap();
    assert_eq!(file.dropped().unwrap(), many);
}

/// So that nobody's junk makes the file longer for good.
#[test]
fn what_was_dropped_longest_ago_is_forgotten_and_may_come_again() {
    let record = |number: usize| {
        let mut hash = [0; 32];
        hash[..8].copy_from_slice(&(number as u64).to_be_bytes());
        SealedRecordHash(hash)
    };
    let half = |from: usize| -> Vec<DroppedForGood> {
        let records = from..from + DROPPED_LIMIT / 2;
        records
            .map(|number| DroppedForGood::PeopleRecord(record(number)))
            .collect()
    };
    let first = SealedPeopleRecord {
        hash: record(0),
        bytes: b"Ana".to_vec(),
    };
    let last = [half(DROPPED_LIMIT / 2), half(DROPPED_LIMIT)].concat();
    let halves = [0, DROPPED_LIMIT / 2, DROPPED_LIMIT].map(half);
    fill(&mut MemoryStore::default(), &halves, &first);
    let folder = Folder::new("dropped-long-ago");
    let mut store = folder.open();
    fill(&mut store, &halves, &first);
    drop(store);
    for _ in 0..2 {
        let mut store = folder.open();
        assert_eq!(store.dropped().unwrap(), last);
        assert_eq!(store.people().unwrap().records, std::slice::from_ref(&first));
        // Compacted at the next opening, as it holds a dropped slot.
        store.add_key_slot(key_slot(3)).unwrap();
        store.drop_key_slots(&[dropped_slot(3)]).unwrap();
    }
    let copy = read(&folder.file()).unwrap();
    let Ok(dropped) = copy.dropped();
    assert_eq!(dropped, last);
}

/// Must not break: E18.9. The key risk of the cover: somebody who has only the file reads what it is called, and nothing newer than what
/// their own claudia was shown.
#[test]
fn the_last_cover_is_the_one_that_counts() {
    let cover = |title: &str, changed| CoverLine {
        title: title.to_owned(),
        description: "On wetlands".to_owned(),
        keywords: vec!["marsh".to_owned(), String::new()],
        app: DocumentApp::Unknown(9),
        created: Some(17),
        changed,
    };
    let folder = Folder::new("cover");
    let mut store = folder.open();
    assert_eq!(store.cover().unwrap(), None);
    store.set_cover(&cover("Thesis", None)).unwrap();
    store.set_cover(&cover("Thesis, final", Some(20))).unwrap();
    let length = || std::fs::metadata(folder.file()).unwrap().len();
    let before = length();
    store.set_cover(&cover("Thesis, final", Some(20))).unwrap();
    assert_eq!(length(), before, "said already");
    drop(store);
    assert_eq!(folder.open().cover().unwrap(), Some(cover("Thesis, final", Some(20))));
    let Ok(copied) = read(&folder.file()).unwrap().cover();
    assert_eq!(copied, Some(cover("Thesis, final", Some(20))));
    let alone = claudia_document_file::cover_in(&folder.file()).unwrap();
    assert_eq!((alone.document, alone.steps), (dot(ANA, 1), 0));
    assert_eq!(alone.cover, Some(cover("Thesis, final", Some(20))));
}

/// What makes some lines of a store dead.
type Way<'a> = &'a dyn Fn(&mut JsonLinesStore);

/// Were one kind of dead line not counted, a file with only these would grow for good.
#[test]
fn covers_replaced_and_people_forgotten_or_dropped_are_compacted() {
    let long = vec![7; 1_200_000];
    let record = |hash| people_record(hash, &long);
    let opening = SealedOpening {
        id: BEN,
        bytes: b"signed".to_vec(),
    };
    let ways: [(&str, Way<'_>); 4] = [
        ("cover", &|store| {
            let cover = |title: String| CoverLine {
                title,
                description: String::new(),
                keywords: Vec::new(),
                app: DocumentApp::Composes,
                created: None,
                changed: None,
            };
            store.set_cover(&cover("T".repeat(long.len()))).unwrap();
            store.set_cover(&cover("Thesis".to_owned())).unwrap();
        }),
        ("forgotten", &|store| {
            store.add_people_record(record(2)).unwrap();
            store.add_people_record(people_record(9, b"Ana")).unwrap();
            let forgotten = ToForget {
                records: vec![record(2).hash],
                ..ToForget::default()
            };
            store.forget_people(&forgotten).unwrap();
        }),
        ("record", &|store| {
            store.add_people_record(record(2)).unwrap();
            let dropped = DroppedForGood::PeopleRecord(record(2).hash);
            store.drop_for_good(&[dropped]).unwrap();
        }),
        ("step", &|store| {
            store.add_opening(opening.clone()).unwrap();
            let id = dot(BEN, 1);
            let bytes = long.clone();
            store.append(SealedStep { id, bytes }).unwrap();
            store.drop_for_good(&[DroppedForGood::Opening(BEN)]).unwrap();
        }),
    ];
    for (way, make) in ways {
        let folder = Folder::new(&format!("compacted-{way}"));
        let mut store = folder.open();
        store.append(sealed(ANA, 1)).unwrap();
        make(&mut store);
        drop(store);
        let length = || std::fs::metadata(folder.file()).unwrap().len();
        let before = length();
        drop(folder.open());
        assert!(length() * 2 < before, "{way}: {before} bytes, then {}", length());
    }
}

/// Each line is right by itself, but no store writes them so.
#[test]
fn what_no_store_writes_twice_or_after_its_drop_is_refused() {
    let folder = Folder::new("people-twice");
    let mut store = folder.open();
    store.add_people_record(people_record(9, b"Ana")).unwrap();
    store.add_key_slot(key_slot(3)).unwrap();
    store.drop_key_slots(&[dropped_slot(3)]).unwrap();
    store.add_epoch_keys(epoch_keys(1)).unwrap();
    let opening = SealedOpening {
        id: BEN,
        bytes: b"signed".to_vec(),
    };
    store.add_opening(opening).unwrap();
    let nobodys = [
        DroppedForGood::Opening(BEN),
        DroppedForGood::PeopleRecord(people_record(9, b"Ana").hash),
    ];
    store.drop_for_good(&nobodys).unwrap();
    drop(store);
    let file = std::fs::read_to_string(folder.file()).unwrap();
    let [first, person, slot, dropped, keys, _, for_good] = file.split_inclusive('\n').collect::<Vec<_>>()[..] else {
        panic!("seven lines")
    };
    for (lines, reason) in [
        ([person, person], "a people record is kept twice"),
        ([slot, slot], "a key slot is kept twice"),
        ([dropped, slot], "a key slot is kept after it was dropped"),
        ([keys, keys], "an epoch's keys are kept twice"),
        ([for_good, person], "a people record is kept after it was dropped"),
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

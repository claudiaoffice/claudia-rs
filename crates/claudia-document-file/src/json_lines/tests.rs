use claudia_core::replication::OpeningId;

use super::*;

/// A new store in a folder of the test's own, which the test deletes.
fn new_store(test: &str) -> (PathBuf, JsonLinesStore) {
    let folder = std::env::temp_dir().join(format!("claudia-document-file-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("document.jsonl");
    let some = Dot {
        opening: claudia_core::replication::OpeningId::from_random(1),
        counter: 1,
    };
    JsonLinesStore::make(&file, some).unwrap();
    let store = JsonLinesStore::open(file, folder.join("session")).unwrap();
    (folder, store)
}

fn step() -> SealedStep {
    SealedStep {
        id: Dot {
            opening: OpeningId::from_random(1),
            counter: 1,
        },
        bytes: vec![1],
    }
}

fn record_of_ana() -> SealedPeopleRecord {
    SealedPeopleRecord {
        hash: claudia_core::storage::SealedRecordHash([5; 32]),
        bytes: b"Ana".to_vec(),
    }
}

/// A write that failed part way, as a full disk leaves it, is cut off by the next write. It cannot be caused without
/// a file system that fails on purpose; what follows it can.
#[test]
fn what_a_failed_write_left_is_cut_off_before_the_next_write() {
    let (folder, mut store) = new_store("failed-write");
    let line = record::line(&Record::Step(step()));
    let whole = [std::fs::read(folder.join("document.jsonl")).unwrap(), line.clone()].concat();
    durable::write_at(
        &store.file,
        b"{\"t\":\"step\",\"id\":{\"o\":\"00000000000000",
        store.length,
    )
    .unwrap();
    let error = store.write_failed(std::io::Error::other("the disk is full"));
    assert!(error.to_string().ends_with("the disk is full"));
    store.append(step()).unwrap();
    assert_eq!(std::fs::read(folder.join("document.jsonl")).unwrap(), whole);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Must not break: E18.13. A file that somebody replaced may be opened again, as nothing was written to it; after a
/// failed flush never, whatever else happened to the file.
#[test]
fn must_not_break_a_failed_flush_is_told_from_a_file_somebody_changed() {
    let (folder, mut store) = new_store("file-state");
    let file = folder.join("document.jsonl");
    assert_eq!(store.file_state(), FileState::AsItWas);
    store.append(step()).unwrap();
    assert_eq!(store.file_state(), FileState::AsItWas, "its own write is no change");
    let whole = std::fs::read(&file).unwrap();
    std::fs::write(&file, [&whole[..], b"more\n"].concat()).unwrap();
    assert_eq!(store.file_state(), FileState::Changed);
    let mut next = step();
    next.id.counter = 2;
    assert!(matches!(store.append(next), Err(Error::Changed { .. })));
    std::fs::write(&file, &whole).unwrap();
    assert_eq!(store.file_state(), FileState::Changed, "a write was refused meanwhile");
    store.flush_failed(std::io::Error::other("the disk failed"));
    assert_eq!(store.file_state(), FileState::Failed);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Must not break: E18.13. The store knows its own file under another name, and never takes another for it, though it
/// looks the same.
#[test]
fn must_not_break_the_store_knows_its_own_file_from_another_one() {
    let (folder, store) = new_store("file-at");
    let (file, moved) = (folder.join("document.jsonl"), folder.join("moved"));
    let whole = std::fs::read(&file).unwrap();
    assert_eq!(store.file_at(&file).unwrap(), FileAt::Own);
    std::fs::rename(&file, &moved).unwrap();
    assert_eq!(store.file_at(&file).unwrap(), FileAt::Missing);
    assert_eq!(store.file_at(&moved).unwrap(), FileAt::Own);
    std::fs::write(&file, &whole).unwrap();
    assert_eq!(store.file_at(&file).unwrap(), FileAt::Other, "a copy");
    std::fs::write(&moved, [&whole[..], b"more\n"].concat()).unwrap();
    assert_eq!(store.file_at(&moved).unwrap(), FileAt::Other, "longer");
    std::fs::write(&moved, vec![b'x'; whole.len()]).unwrap();
    assert_eq!(
        store.file_at(&moved).unwrap(),
        FileAt::Other,
        "as long, with another end"
    );
    drop(store);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_file_ends_whole_only_after_a_line_break() {
    let (folder, store) = new_store("ends-whole");
    let file = folder.join("document.jsonl");
    assert!(crate::ends_whole(&file).unwrap());
    drop(store);
    for cut_short in ["", "{\"claudia\":3,"] {
        std::fs::write(&file, cut_short).unwrap();
        assert!(!crate::ends_whole(&file).unwrap(), "{cut_short:?}");
    }
    std::fs::remove_file(&file).unwrap();
    assert!(crate::ends_whole(&file).is_err());
    std::fs::remove_dir_all(&folder).unwrap();
}

/// A line that is another record than the store remembers there, as somebody changed the file, is never taken for the one
/// asked for; nor is a line the file no longer reaches.
#[test]
fn a_line_that_is_not_what_the_store_remembers_is_an_error() {
    let (folder, mut store) = new_store("another-record");
    let entry = SealedLock {
        id: step().id,
        bytes: vec![2],
    };
    let address = BlobAddress([1; 32]);
    store.append(step()).unwrap();
    store.append_lock(entry.clone()).unwrap();
    store.put_blob(address, b"picture").unwrap();
    store.prune_locks(&[], b"floor").unwrap();
    assert_eq!(store.step(step().id).unwrap(), Some(step()));
    assert_eq!(store.locks().unwrap(), [entry]);
    assert_eq!(store.blob(&address).unwrap().unwrap(), b"picture");
    assert_eq!(store.lock_floor().unwrap().unwrap(), b"floor");

    let (of_the_step, of_the_lock) = (store.index.steps[0].1, store.index.locks[0].1);
    store.index.steps[0].1 = of_the_lock;
    assert!(matches!(store.step(step().id), Err(Error::Corrupt { .. })));
    store.index.steps[0].1 = of_the_step;
    store.index.blobs.insert(address, of_the_step);
    store.index.floor = Some(of_the_step);
    store.index.locks[0].1 = of_the_step;
    assert!(matches!(store.blob(&address), Err(Error::Corrupt { .. })));
    assert!(matches!(store.lock_floor(), Err(Error::Corrupt { .. })));
    assert!(matches!(store.locks(), Err(Error::Corrupt { .. })));
    store.file.set_len(of_the_step.offset + 1).unwrap();
    assert!(matches!(store.step(step().id), Err(Error::Io { .. })));
    std::fs::remove_dir_all(&folder).unwrap();
}

/// A failed flush cannot be caused without a file system that fails on purpose; what follows it can.
#[test]
fn a_failed_flush_cuts_off_its_line_and_refuses_every_write_after_it() {
    let (folder, mut store) = new_store("failed-flush");
    let before = std::fs::read(folder.join("document.jsonl")).unwrap();
    let step = step();
    let line = record::line(&Record::Step(step.clone()));
    durable::write_at(&store.file, &line, store.length).unwrap();
    let error = store.flush_failed(std::io::Error::other("the disk failed"));
    assert!(error.to_string().ends_with("the disk failed"));
    assert_eq!(std::fs::read(folder.join("document.jsonl")).unwrap(), before);
    let error = store.append(step).unwrap_err();
    assert!(matches!(&error, Error::Failed { .. }));
    assert!(
        error
            .to_string()
            .ends_with("the store writes nothing more until the program restarts")
    );
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The same for people records and key slots.
#[test]
fn a_line_that_is_not_the_person_or_slot_remembered_is_an_error() {
    let (folder, mut store) = new_store("another-person");
    let slot = SealedKeySlot {
        hash: claudia_core::storage::KeySlotHash([3; 32]),
        bytes: vec![4],
    };
    store.append(step()).unwrap();
    store.add_people_record(record_of_ana()).unwrap();
    store.add_key_slot(slot.clone()).unwrap();
    assert_eq!(store.people().unwrap().records, [record_of_ana()]);
    let of_the_step = store.index.steps[0].1;
    let of_the_slot = store.index.key_slots.insert(slot.hash, of_the_step).unwrap();
    assert!(matches!(store.people(), Err(Error::Corrupt { .. })));
    store.index.key_slots.insert(slot.hash, of_the_slot);
    assert!(store.people().is_ok());
    store.index.people[0].1 = of_the_step;
    assert!(matches!(store.people(), Err(Error::Corrupt { .. })));
    std::fs::remove_dir_all(&folder).unwrap();
}

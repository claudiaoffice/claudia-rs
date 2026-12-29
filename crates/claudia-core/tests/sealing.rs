//! Sealed steps (D3025, D3051, D3052): the bytes storage and peers hold, and the in-memory store.

mod document;

use claudia_core::replication::{
    AllowAll, AuthorId, Dot, DotRange, Key, OpeningId, Primitive, Primitives, Step, Value, VersionVector,
};
use claudia_core::storage::{BlobAddress, MemoryStore, STEP_FORMAT, SealedStep, Store, UnsealError};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);

fn dot(opening: OpeningId, counter: u64) -> Dot {
    Dot { opening, counter }
}

/// A step with one primitive of each kind.
fn step() -> Step<Primitives> {
    Step {
        id: dot(ANA, 3),
        author: AuthorId(7),
        time: 1_700_000_000,
        parents: vec![dot(BEN, 1)],
        branch: dot(ANA, 3),
        undoes: Some(dot(ANA, 2)),
        lamport: 4,
        payload: Primitives(vec![
            Primitive::Insert {
                sequence: Key::of_document("text"),
                after: None,
                text: "hi".to_owned(),
            },
            Primitive::InsertIds {
                sequence: Key::of(dot(ANA, 1), "rows"),
                after: Some(dot(ANA, 2)),
                count: 2,
            },
            Primitive::Delete {
                sequence: Key::of_document("text"),
                ranges: vec![DotRange {
                    opening: BEN,
                    first: 1,
                    last: 1,
                }],
            },
            Primitive::DeleteIds {
                sequence: Key::of(dot(ANA, 1), "rows"),
                ranges: vec![DotRange {
                    opening: ANA,
                    first: 4,
                    last: 4,
                }],
            },
            Primitive::Set {
                register: Key::of(dot(ANA, 1), "name"),
                value: Some(Value::Text("x".to_owned())),
                replaces: vec![],
            },
            Primitive::Revive {
                sequence: Key::of_document("text"),
                ranges: vec![DotRange {
                    opening: BEN,
                    first: 2,
                    last: 2,
                }],
                of: dot(BEN, 3),
            },
            Primitive::ReviveIds {
                sequence: Key::of(dot(ANA, 1), "rows"),
                ranges: vec![DotRange {
                    opening: ANA,
                    first: 5,
                    last: 5,
                }],
                of: dot(BEN, 4),
            },
        ]),
    }
}

fn sealed(bytes: Vec<u8>) -> SealedStep {
    SealedStep { id: dot(ANA, 3), bytes }
}

#[test]
fn a_sealed_step_unseals_to_itself() {
    let step = step();
    let sealed = SealedStep::seal(&step);
    assert_eq!(sealed.id, step.id);
    assert_eq!(sealed.unseal(), Ok(step));
}

/// postcard is not self-describing: a change to a field of a step changes the format without a word. This test pins
/// the bytes of format 2, so that such a change is seen and given a new format version.
#[test]
fn the_bytes_of_format_2_do_not_change() {
    let bytes = SealedStep::seal(&step()).bytes;
    let golden: &[u8] = &[
        2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 161, 26, 3, 7, 128, 226, 207, 170, 6, 1, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 190, 17, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 161, 26, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 161, 26, 2, 4, 7, 0, 4, 116, 101, 120, 116, 0, 0, 2, 104, 105, 1, 4, 114, 111, 119, 115, 1,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 161, 26, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 161, 26, 2,
        2, 2, 4, 116, 101, 120, 116, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 190, 17, 1, 1, 3, 4, 114, 111,
        119, 115, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 161, 26, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        161, 26, 4, 4, 4, 4, 110, 97, 109, 101, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 161, 26, 1, 1, 1, 1, 120,
        0, 5, 4, 116, 101, 120, 116, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 190, 17, 2, 2, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 190, 17, 3, 6, 4, 114, 111, 119, 115, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 161,
        26, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 161, 26, 5, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        190, 17, 4,
    ];
    assert_eq!(bytes, golden);
}

#[test]
fn a_step_of_a_newer_format_is_refused_cleanly() {
    let mut bytes = SealedStep::seal(&step()).bytes;
    bytes[0] = STEP_FORMAT + 1;
    let error = sealed(bytes).unseal().unwrap_err();
    assert_eq!(error, UnsealError::NewerFormat { found: STEP_FORMAT + 1 });
    assert!(error.to_string().contains("newer"));
}

#[test]
fn bytes_that_are_not_a_step_are_malformed() {
    let whole = SealedStep::seal(&step()).bytes;
    let mut older = whole.clone();
    older[0] = 0;
    let mut longer = whole.clone();
    longer.push(0);
    for bytes in [
        vec![],
        older,
        longer,
        whole[..whole.len() - 1].to_vec(),
        vec![STEP_FORMAT, 255],
    ] {
        assert_eq!(sealed(bytes).unseal(), Err(UnsealError::Malformed));
    }
    assert_eq!(UnsealError::Malformed.to_string(), "the bytes are not a step");
}

#[test]
fn a_step_kept_under_another_id_is_refused() {
    let mut other = SealedStep::seal(&step());
    other.id = dot(BEN, 9);
    let error = other.unseal().unwrap_err();
    assert_eq!(error, UnsealError::OtherId { found: dot(ANA, 3) });
    assert!(error.to_string().contains("not the one named"));
}

fn sealed_at(opening: OpeningId, counter: u64) -> SealedStep {
    SealedStep {
        id: dot(opening, counter),
        bytes: counter.to_be_bytes().to_vec(),
    }
}

#[test]
fn the_memory_store_finds_steps_by_id_and_by_version_vector_in_the_order_appended() {
    let mut store = MemoryStore::default();
    let appended = [
        sealed_at(ANA, 1),
        sealed_at(BEN, 1),
        sealed_at(ANA, 2),
        sealed_at(BEN, 2),
    ];
    for step in appended.clone() {
        let Ok(()) = store.append(step);
    }
    assert_eq!(store.step(dot(BEN, 2)), Ok(Some(sealed_at(BEN, 2))));
    assert_eq!(store.step(dot(BEN, 3)), Ok(None));
    assert_eq!(store.missing_from(&VersionVector::default()), Ok(appended.to_vec()));
    let mut ana = document::replica(ANA);
    for _ in 0..2 {
        ana.make(AuthorId(7), 0, Primitives::default(), &AllowAll)
            .expect("nothing holds what it touches");
    }
    assert_eq!(
        store.missing_from(ana.history().version_vector()),
        Ok(vec![sealed_at(BEN, 1), sealed_at(BEN, 2)])
    );
}

#[test]
fn the_memory_store_keeps_the_first_blob_at_an_address() {
    let mut store = MemoryStore::default();
    let address = BlobAddress([7; 32]);
    let Ok(()) = store.put_blob(address, b"picture");
    let Ok(()) = store.put_blob(address, b"other");
    assert_eq!(store.blob(&address), Ok(Some(b"picture".to_vec())));
    assert_eq!(store.blob(&BlobAddress([8; 32])), Ok(None));
}

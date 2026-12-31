//! One of each sealed object, made by a second program (`vectors/make.py`), which knows the decisions and nothing of this code. What
//! both agree on is what another version of claudia will have to read.

use claudia_encrypt::{
    AccessKey, EntryKey, EntryMarks, EpochKeyHashes, ObjectKey, PRIVATE_KEY, ReceivingKeyPair, Secret,
};

use super::*;

fn vector(name: &str) -> Vec<u8> {
    let made: BTreeMap<String, String> = serde_json::from_str(include_str!("../vectors/vectors.json")).unwrap();
    let hex = made[name].as_bytes();
    let digit = |digit: u8| u8::try_from(char::from(digit).to_digit(16).unwrap()).unwrap();
    hex.chunks(2).map(|pair| digit(pair[0]) << 4 | digit(pair[1])).collect()
}

fn private(number: u16) -> [u8; PRIVATE_KEY] {
    let mut private = [0; PRIVATE_KEY];
    private[PRIVATE_KEY - 2..].copy_from_slice(&number.to_be_bytes());
    private
}

const OWN: [u8; 32] = [9; 32];
const MADE_IN: PeopleRecordId = PeopleRecordId([0xe0; 32]);

/// The keys of the line, by the entry for whoever has the secret `OWN`.
fn keys() -> EpochKeys {
    let line = EpochKeysLine::of_bytes(&vector("epoch keys")).unwrap();
    line.open(EntryKey::Own(&Secret::new(OWN))).unwrap()
}

#[test]
fn the_line_of_an_epochs_keys_reads_as_another_program_wrote_it() {
    let bytes = vector("epoch keys");
    let line = EpochKeysLine::of_bytes(&bytes).unwrap();
    assert_eq!(line.to_bytes(), bytes);
    let keys = keys();
    let ben = ReceivingKeyPair::of_private(&private(0xbe11)).unwrap();
    assert_eq!(
        line.open(EntryKey::Receiving(&ben, &EntryMarks([12; 32]))),
        Some(keys.clone())
    );
    let older: Vec<(&EpochKeyHashes, EpochKeys)> = line.open_older(&keys).collect();
    assert!(matches!(&older[..], [(hashes, older)] if older.fit(hashes)));
    let laptop = ReceivingKeyPair::of_private(&private(0x1a97)).unwrap();
    let access_key = AccessKey::new([10; 32]);
    assert_eq!(line.access_key(&keys), Some(access_key.clone()));
    assert_eq!(line.access_key_for(&laptop), Some(access_key.clone()));
    assert_eq!(access_key.hash().to_vec(), vector("access key hash"));
}

#[test]
fn what_ben_did_reads_as_another_program_wrote_it() {
    let keys = keys();
    let record = vector("opening record");
    let clear = check_opening(thesis(), &record).unwrap();
    assert_eq!(clear.epoch, MADE_IN);
    let opened = open_opening(&record, &keys).unwrap();
    let ben = SigningKeyPair::of_private(&private(0xbe11)).unwrap();
    assert!(opened.is_signed_by(&ben.public()));
    assert_eq!((opened.record.user, opened.record.device), (BEN, DeviceId([4; 32])));
    assert_eq!(opened.record.knew, [MADE_IN].into());

    let place = Place {
        document: thesis(),
        opening: clear.id,
    };
    let own = |counter| Dot {
        opening: OpeningId::from_bytes(clear.id),
        counter,
    };
    let first = Dot {
        opening: OpeningId::from_random(1),
        counter: 1,
    };
    let step = vector("step");
    let entry = check_entry(Stream::Steps, &step, &place, &clear.key).unwrap();
    assert_eq!((entry.previous, entry.epoch), (sha256(&record), None));
    assert_eq!(
        hash_of(Stream::Steps, &step).unwrap().to_vec(),
        vector("hash of the step")
    );
    let opened = open_step(&step, &place, &keys, opened.record.user).unwrap();
    let expected = Step {
        id: own(1),
        author: BEN,
        time: 1001,
        parents: vec![first],
        branch: first,
        undoes: None,
        lamport: 2,
        payload: Primitives(vec![Primitive::Insert {
            sequence: Key::of_document("body"),
            after: None,
            text: "Hello Ana".to_owned(),
        }]),
    };
    assert_eq!((opened.step, opened.knew), (expected, Some([MADE_IN].into())));

    let claim = vector("claim");
    let entry = check_entry(Stream::Locks, &claim, &place, &clear.key).unwrap();
    assert_eq!((entry.previous, entry.epoch), (sha256(&record), Some(MADE_IN)));
    let opened = open_lock(&claim, &place, &keys, BEN).unwrap().entry;
    let holds = vec![DotRange {
        opening: OpeningId::from_bytes(clear.id),
        first: 1,
        last: 5,
    }];
    let expected = LockEntry {
        id: own(1),
        author: BEN,
        time: 1002,
        parents: vec![own(1)],
        lamport: 3,
        kind: LockKind::Claim { holds },
    };
    assert_eq!(opened, expected);

    for (name, what, said) in [
        ("presence", SharedPlace::Presence { number: 7 }, "where Ben is"),
        (
            "preview",
            SharedPlace::Preview { claim: 1, number: 8 },
            "what Ben types",
        ),
    ] {
        let bytes = vector(name);
        let checked = check_place(what, &bytes, &place, &clear.key).unwrap();
        assert_eq!(checked.epoch, MADE_IN);
        assert_eq!(*open_place(what, &checked, &place, &keys).unwrap(), said.as_bytes());
    }
}

#[test]
fn people_records_and_unfinished_typing_read_as_another_program_wrote_them() {
    let keys = keys();
    let ana = SigningKeyPair::of_private(&private(0xa11a)).unwrap().public();
    let keys_of = |epoch| (epoch == MADE_IN).then_some(&keys);
    for (name, said) in [("people record", "Ben accepts"), ("founding record", "Ana founded it")] {
        let opened = open_people_record(thesis(), &vector(name), keys_of, [&keys]);
        assert!(
            matches!(opened, OpenedRecord::Record(record) if *record.signed == said.as_bytes() && record.is_sealed_by(&ana)),
            "{name}"
        );
    }
    let typing = ObjectKey::of_unfinished_typing(&Secret::new(OWN));
    assert_eq!(*typing.open(&[], &vector("unfinished typing")).unwrap(), b"secret plan");
}

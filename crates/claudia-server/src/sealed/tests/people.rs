//! People records and the lines that give an epoch's keys, each by itself.

use claudia_encrypt::{AccessKey, EntryKey, EntryMarks, KeyHolder, ReceivingKeyPair, Secret};

use super::*;

/// The pair Ana signs with.
fn ana() -> SigningKeyPair {
    let mut private = [0; claudia_encrypt::PRIVATE_KEY];
    private[40] = 1;
    SigningKeyPair::of_private(&private).unwrap()
}

const OTHER: PeopleRecordId = PeopleRecordId([8; 32]);

#[test]
fn a_record_opens_with_the_keys_of_each_of_its_epochs() {
    let (one, other, third) = (
        EpochKeys::draw().unwrap(),
        EpochKeys::draw().unwrap(),
        EpochKeys::draw().unwrap(),
    );
    let sealed = seal_people_record(
        thesis(),
        b"Ben is in",
        &[(Some(EPOCH), &one), (Some(OTHER), &other)],
        &ana(),
    )
    .unwrap()
    .unwrap();
    let clear = read_people_record(&sealed).unwrap();
    assert_eq!(clear.id.0, sha256(b"Ben is in"));
    assert_eq!(clear.epochs, [EPOCH, OTHER]);
    let open = |document, epoch: PeopleRecordId, keys: &EpochKeys| {
        open_people_record(document, &sealed, |of| (of == epoch).then_some(keys), [])
    };
    for (epoch, keys) in [(EPOCH, &one), (OTHER, &other), (EPOCH, &one.for_viewer())] {
        let OpenedRecord::Record(record) = open(thesis(), epoch, keys) else {
            panic!("it opens");
        };
        assert_eq!(*record.signed, b"Ben is in");
        assert!(
            record.is_sealed_by(&ana().public()) && !record.is_sealed_by(&SigningKeyPair::draw().unwrap().public())
        );
        assert_eq!(format!("{record:?}"), "SealedRecord { .. }");
    }
    assert_eq!(open(thesis(), PeopleRecordId([9; 32]), &one), OpenedRecord::Waits);
    let of_both = |document, one, other| {
        let keys_of = |of| Some(if of == EPOCH { one } else { other });
        open_people_record(document, &sealed, keys_of, [])
    };
    assert_eq!(
        of_both(thesis(), &third, &third),
        OpenedRecord::Broken,
        "it says that they open it"
    );
    assert_eq!(of_both(budget(), &one, &other), OpenedRecord::Broken);
}

/// A changed claudia seals a record rightly for one epoch and wrongly for another. Were it dropped by who has only the other's keys, they
/// would lack it for good, while everybody else goes by it.
#[test]
fn a_record_that_one_of_its_epochs_does_not_open_waits_for_the_others() {
    let (one, other, wrong) = (
        EpochKeys::draw().unwrap(),
        EpochKeys::draw().unwrap(),
        EpochKeys::draw().unwrap(),
    );
    let sealed = seal_people_record(
        thesis(),
        b"Ben is in",
        &[(Some(EPOCH), &wrong), (Some(OTHER), &other)],
        &ana(),
    )
    .unwrap()
    .unwrap();
    let open = |has_other: bool| {
        let keys_of = |of| match of {
            EPOCH => Some(&one),
            _ => has_other.then_some(&other),
        };
        open_people_record(thesis(), &sealed, keys_of, [])
    };
    assert_eq!(open(false), OpenedRecord::Waits);
    assert!(matches!(open(true), OpenedRecord::Record(record) if *record.signed == b"Ben is in"));
}

/// They stand before any epoch, whose record is made after them.
#[test]
fn a_founding_record_opens_with_the_right_keys_among_all_that_are_here() {
    let (first, later) = (EpochKeys::draw().unwrap(), EpochKeys::draw().unwrap());
    let sealed = seal_people_record(thesis(), b"Ana founded it", &[(None, &first)], &ana())
        .unwrap()
        .unwrap();
    assert_eq!(read_people_record(&sealed).unwrap().epochs, []);
    let open = |any: &[&EpochKeys]| open_people_record(thesis(), &sealed, |_| None, any.iter().copied());
    assert!(matches!(open(&[&later, &first]), OpenedRecord::Record(record) if *record.signed == b"Ana founded it"));
    assert_eq!(open(&[&later]), OpenedRecord::Waits);
    assert_eq!(open(&[]), OpenedRecord::Waits);
}

/// Must not break: E18.9. Carla may only look. She seals Ben's acceptance once more: were it another record then, his code would
/// seem to be used twice, and he would be out.
#[test]
fn must_not_break_a_record_sealed_again_is_the_same_record() {
    let keys = EpochKeys::draw().unwrap();
    let seal = || {
        seal_people_record(thesis(), b"Ben accepts", &[(Some(EPOCH), &keys)], &ana())
            .unwrap()
            .unwrap()
    };
    let (one, other) = (seal(), seal());
    assert_ne!(one, other);
    let id = |bytes: &[u8]| read_people_record(bytes).unwrap().id;
    assert_eq!(id(&one), id(&other));
    // One that says to be another is none.
    let mut renamed = one;
    renamed[1] ^= 1;
    assert_eq!(
        open_people_record(thesis(), &renamed, |_| Some(&keys), []),
        OpenedRecord::Broken
    );
}

/// The size of a record would otherwise tell how long somebody's name is.
#[test]
fn records_that_differ_a_little_in_length_have_one_size() {
    let keys = EpochKeys::draw().unwrap();
    let size = |length: usize| {
        let sealed = seal_people_record(thesis(), &vec![1; length], &[(Some(EPOCH), &keys)], &ana());
        sealed.unwrap().unwrap().len()
    };
    assert_eq!(size(1), size(156));
    assert_eq!(size(157), size(156) + 256);
}

#[test]
fn a_line_of_keys_gives_each_what_they_are_to_have() {
    let (keys, older) = (EpochKeys::draw().unwrap(), EpochKeys::draw().unwrap());
    let ana = Secret::new([1; 32]);
    let (ben, laptop) = (ReceivingKeyPair::draw().unwrap(), ReceivingKeyPair::draw().unwrap());
    let access_key = AccessKey::draw().unwrap();
    let viewers = keys.for_viewer();
    let marks = EntryMarks::draw().unwrap();
    let holders = [
        (KeyHolder::Own(&ana), &keys),
        (KeyHolder::Receiving(&ben.public().unwrap()), &viewers),
    ];
    let new = NewEpoch {
        follows: &[&older],
        access_key: &access_key,
        devices: &[laptop.public().unwrap()],
    };
    let line = EpochKeysLine::of(&keys, &holders, &marks, Some(new)).unwrap().unwrap();
    let bytes = line.to_bytes();
    assert_eq!(EpochKeysLine::of_bytes(&bytes), Some(line.clone()));
    assert_eq!(hash_of_line(&bytes).0, sha256(&bytes));
    assert_eq!(line.open(EntryKey::Own(&ana)), Some(keys.clone()));
    let bens = line.open(EntryKey::Receiving(&ben, &marks)).unwrap();
    assert_eq!(bens, viewers);
    assert_eq!(line.open(EntryKey::Receiving(&laptop, &marks)), None);
    let read_back = |keys: &EpochKeys| line.open_older(keys).map(|(_, older)| older).collect::<Vec<_>>();
    assert_eq!(read_back(&keys), std::slice::from_ref(&older));
    assert_eq!(read_back(&bens), [older.for_viewer()]);
    assert_eq!(line.access_key(&bens), Some(access_key.clone()));
    assert_eq!(line.access_key_for(&laptop), Some(access_key.clone()));
    assert_eq!(line.access_key_for(&ben), None);
}

#[test]
fn a_line_that_shares_keys_gives_no_access_key_and_viewers_make_none() {
    let (keys, older) = (EpochKeys::draw().unwrap(), EpochKeys::draw().unwrap());
    let ana = Secret::new([1; 32]);
    let marks = EntryMarks::draw().unwrap();
    let holders = [(KeyHolder::Own(&ana), &keys)];
    let shared = EpochKeysLine::of(&keys, &holders, &marks, None).unwrap().unwrap();
    let bytes = shared.to_bytes();
    assert_eq!(EpochKeysLine::of_bytes(&bytes), Some(shared.clone()));
    let longer = [bytes.as_slice(), &[0]].concat();
    assert_eq!(EpochKeysLine::of_bytes(&longer), None, "something is left over");
    assert_eq!(shared.access_key(&keys), None);
    assert_eq!(
        EpochKeysLine::of(&keys.for_viewer(), &holders, &marks, None).unwrap(),
        None
    );
    let access_key = AccessKey::draw().unwrap();
    let new = NewEpoch {
        follows: &[&older.for_viewer()],
        access_key: &access_key,
        devices: &[],
    };
    assert_eq!(EpochKeysLine::of(&keys, &holders, &marks, Some(new)).unwrap(), None);
}

#[test]
fn a_record_is_sealed_for_the_epochs_it_names_and_at_least_one() {
    let keys = EpochKeys::draw().unwrap();
    let seal = |epochs: &[(Option<PeopleRecordId>, &EpochKeys)]| {
        let sealed = seal_people_record(thesis(), b"Ben is in", epochs, &ana()).unwrap();
        sealed.is_some()
    };
    assert!(!seal(&[]) && !seal(&[(None, &keys), (Some(EPOCH), &keys)]));
    assert!(seal(&[(None, &keys)]) && seal(&[(Some(EPOCH), &keys); 64]) && !seal(&[(Some(EPOCH), &keys); 65]));
}

/// Were it dropped, this device would lack it for good once it is updated.
#[test]
fn a_record_that_a_later_version_sealed_waits() {
    let keys = EpochKeys::draw().unwrap();
    let mut sealed = seal_people_record(thesis(), b"Ben is in", &[(Some(EPOCH), &keys)], &ana())
        .unwrap()
        .unwrap();
    let open = |bytes: &[u8]| open_people_record(thesis(), bytes, |_| Some(&keys), []);
    sealed[0] = VERSION + 1;
    assert_eq!(open(&sealed), OpenedRecord::Waits);
    sealed[0] = 0;
    assert_eq!((open(&sealed), open(&[])), (OpenedRecord::Broken, OpenedRecord::Broken));
}

/// Nobody but its signer says for whom it is sealed: whatever is changed in the clear, it opens no more.
#[test]
fn no_changed_byte_of_a_sealed_record_passes() {
    let (one, other) = (EpochKeys::draw().unwrap(), EpochKeys::draw().unwrap());
    let sealed = seal_people_record(
        thesis(),
        b"Ben is in",
        &[(Some(EPOCH), &one), (Some(OTHER), &other)],
        &ana(),
    );
    let sealed = sealed.unwrap().unwrap();
    for at in 0..sealed.len() {
        let mut changed = sealed.clone();
        changed[at] ^= 1;
        let opened = open_people_record(
            thesis(),
            &changed,
            |epoch| Some(if epoch == EPOCH { &one } else { &other }),
            [],
        );
        assert!(!matches!(opened, OpenedRecord::Record(_)), "changed at {at}");
    }
}

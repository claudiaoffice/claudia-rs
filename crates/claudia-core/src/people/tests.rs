use std::collections::BTreeMap;

use proptest::prelude::*;

use super::*;
use crate::replication::OpeningId;

mod came_in;
mod epochs;

const THESIS: Dot = Dot {
    opening: OpeningId::from_random(1),
    counter: 1,
};
const ANA: AuthorId = AuthorId(0xa);
const STRANGER: AuthorId = AuthorId(0xc);

/// The keys of whoever is called `whose`, which nobody else has.
fn keys(whose: &str) -> PublicKeys {
    PublicKeys {
        signing: PublicKey(format!("{whose} signs").into_bytes()),
        receiving: PublicKey(format!("{whose} receives").into_bytes()),
    }
}

/// The records of a document, each under an id that stands for its hash.
#[derive(Default)]
struct Records(BTreeMap<PeopleRecordId, PeopleRecord>);

impl Records {
    /// The record `number`, signed by `signer`, who knew the records `knew`.
    fn add(&mut self, number: u8, signer: &str, knew: &[u8], change: PeopleChange) {
        let record = PeopleRecord {
            signer: keys(signer).signing,
            knew: knew.iter().map(|&knew| id(knew)).collect(),
            change,
        };
        self.0.insert(id(number), record);
    }

    /// Ana's document: record 1 makes her the owner, 2 names her slot.
    fn of_anas_document() -> Self {
        let mut records = Self::default();
        records.add(1, "Ana", &[], founded("Ana", ANA));
        records.add(2, "Ana", &[1], slot_made(2));
        records
    }

    fn people(&self) -> People {
        People::of(id(1), &self.0).unwrap()
    }

    fn anas_slot(&self) -> Option<KeySlotHash> {
        self.people().user(ANA).unwrap().key_slot
    }
}

fn id(number: u8) -> PeopleRecordId {
    PeopleRecordId([number; 32])
}

fn slot(number: u8) -> KeySlotHash {
    KeySlotHash([number; 32])
}

fn slot_made(number: u8) -> PeopleChange {
    PeopleChange::KeySlotMade { key_slot: slot(number) }
}

fn founded(name: &str, user: AuthorId) -> PeopleChange {
    PeopleChange::Founded {
        document: THESIS,
        user,
        name: name.to_owned(),
        keys: keys(name),
    }
}

#[test]
fn the_first_record_makes_the_owner_and_the_second_names_her_slot() {
    let mut records = Records::default();
    records.add(1, "Ana", &[], founded("Ana", ANA));
    assert_eq!(records.anas_slot(), None);
    records.add(2, "Ana", &[1], slot_made(2));
    let people = records.people();
    let ana = User {
        name: "Ana".to_owned(),
        role: Role::Owner,
        keys: keys("Ana"),
        key_slot: Some(slot(2)),
        confirmed: true,
        locks_until: BTreeMap::new(),
    };
    assert_eq!(people.users().collect::<Vec<_>>(), [(ANA, &ana)]);
    assert_eq!((people.first_record(), people.document()), (id(1), THESIS));
    assert_eq!((people.founder(), people.user(STRANGER)), (ANA, None));
    let anas = keys("Ana");
    assert!(people.keeps_what_is_signed_with(&anas.signing) && !people.keeps_what_is_signed_with(&anas.receiving));
    assert!(people.names_slot(slot(2)) && !people.names_slot(slot(3)));
}

/// Somebody with a changed claudia can add any record; only what builds on the first one, signed by whom it needs, counts.
#[test]
fn a_record_that_is_no_first_one_makes_no_people() {
    let mut records = Records::of_anas_document();
    records.add(8, "Stranger", &[], founded("Ana", STRANGER));
    records.add(9, "Stranger", &[1], founded("Stranger", STRANGER));
    assert_eq!(records.people(), Records::of_anas_document().people());
    for no_first in [2, 7, 8, 9] {
        assert_eq!(People::of(id(no_first), &records.0), None, "{no_first}");
    }
}

#[test]
fn what_somebody_else_signed_changes_nothing() {
    let mut records = Records::default();
    records.add(1, "Ana", &[], founded("Ana", ANA));
    records.add(2, "Stranger", &[1], slot_made(1));
    assert_eq!(records.anas_slot(), None);
}

#[test]
fn a_record_waits_for_those_it_builds_on() {
    let mut records = Records::default();
    records.add(1, "Ana", &[], founded("Ana", ANA));
    records.add(4, "Ana", &[], slot_made(4));
    records.add(3, "Ana", &[1, 5], slot_made(3));
    assert_eq!(records.anas_slot(), None);
    records.add(5, "Ana", &[1], founded("Ana", ANA));
    assert_eq!(records.anas_slot(), Some(slot(3)));
}

#[test]
fn a_record_reads_back_as_it_was_written() {
    let mut records = Records::of_anas_document();
    records.add(3, "Ana", &[1, 2], slot_made(3));
    for record in records.0.values() {
        let bytes = record.to_bytes();
        assert_eq!(bytes[0], VERSION);
        assert_eq!(PeopleRecord::of_bytes(&bytes).as_ref(), Some(record));
        assert_eq!(
            PeopleRecord::of_bytes(&[&bytes[..], &[0]].concat()),
            None,
            "more than a record"
        );
        assert_eq!(PeopleRecord::of_bytes(&bytes[..bytes.len() - 1]), None, "less than one");
        assert_eq!(
            PeopleRecord::of_bytes(&[&[VERSION - 1], &bytes[1..]].concat()),
            None,
            "another version"
        );
    }
}

#[test]
fn no_name_is_in_what_debug_prints() {
    let records = Records::of_anas_document();
    let printed = format!("{:?} {:?}", records.people(), records.0.values().collect::<Vec<_>>());
    assert!(
        printed.contains("Founded") && printed.contains("KeySlotMade"),
        "{printed}"
    );
    assert!(printed.contains("Owner") && !printed.contains("Ana"), "{printed}");
}

/// Up to nine records after Ana's first, numbered from 2, that build on each other at random, signed by anybody.
fn any_records() -> impl Strategy<Value = Vec<(u8, PeopleRecord)>> {
    let change = (any::<bool>(), 1..11_u8).prop_map(
        |(founds, number)| {
            if founds { founded("Ana", ANA) } else { slot_made(number) }
        },
    );
    let signer = prop_oneof![3 => Just("Ana"), 1 => Just("Stranger")];
    let knew = proptest::collection::btree_set(1..11_u8, 0..3);
    let record = (signer, knew, change).prop_map(|(signer, knew, change)| PeopleRecord {
        signer: keys(signer).signing,
        knew: knew.into_iter().map(id).collect(),
        change,
    });
    proptest::collection::vec(record, 1..10).prop_map(|records| (2..).zip(records).collect())
}

proptest! {
    /// Whatever else is there, Ana stays the owner; and a record that counts goes on counting whatever comes later, so that
    /// devices agree once they have the same records.
    #[test]
    fn records_that_come_later_take_nothing_away(records in any_records()) {
        let mut came = Records::default();
        came.add(1, "Ana", &[], founded("Ana", ANA));
        let mut had_slot = false;
        for (number, record) in records {
            came.0.insert(id(number), record);
            let people = came.people();
            let ana = people.user(ANA).unwrap();
            prop_assert_eq!((people.users().count(), ana.role), (1, Role::Owner));
            prop_assert!(!had_slot || ana.key_slot.is_some());
            had_slot = ana.key_slot.is_some();
        }
    }
}

/// Any connected device can add records that build on one another, as many as a device keeps (D3205): they are worked
/// through once each, not once for each of them.
#[test]
fn a_long_chain_of_records_holds_nothing_up() {
    let long = |number: u32| {
        let mut id = [0; 32];
        id[..4].copy_from_slice(&number.to_be_bytes());
        PeopleRecordId(id)
    };
    let mut records = Records::of_anas_document();
    let link = |knew| PeopleRecord {
        signer: keys("stranger").signing,
        knew: [knew].into(),
        change: slot_made(9),
    };
    records.0.insert(long(20_000), link(id(1)));
    // Each under a lower id than the one it builds on, so that no pass through them in order finds two at once.
    for number in (1..20_000).rev() {
        records.0.insert(long(number), link(long(number + 1)));
    }
    // Ana's own record at the end of it still counts.
    records.0.remove(&id(2));
    records.add(3, "Ana", &[1], slot_made(3));
    records.0.get_mut(&id(3)).unwrap().knew = [long(1)].into();
    assert_eq!(records.anas_slot(), Some(slot(3)));
}

/// A cover called `title`, about `description`, in place of those the records `replaces` set.
fn cover(title: &str, description: &str, replaces: &[u8]) -> PeopleChange {
    let cover = Cover {
        title: title.to_owned(),
        description: description.to_owned(),
        keywords: vec![format!("about {description}")],
        app: DocumentApp::Composes,
        created: 100,
    };
    PeopleChange::CoverSet {
        cover,
        replaces: replaces.iter().map(|&number| id(number)).collect(),
    }
}

impl Records {
    /// The title and the description that count.
    fn title_and_description(&self) -> Option<(String, String)> {
        let cover = self.people().cover(&self.0)?;
        assert_eq!(cover.keywords, [format!("about {}", cover.description)]);
        Some((cover.title, cover.description))
    }
}

fn said(title: &str, description: &str) -> (String, String) {
    (title.to_owned(), description.to_owned())
}

#[test]
fn the_cover_that_counts_is_the_last_of_somebody_who_may_edit_and_its_title_the_owners() {
    let mut records = Records::of_anas_document();
    assert_eq!(records.title_and_description(), None);
    records.add(10, "Ana", &[2], cover("Thesis", "rivers", &[]));
    assert_eq!(records.title_and_description(), Some(said("Thesis", "rivers")));
    records.add(4, "Ana", &[10], came_in::invited("Ben", Role::Editor, "code 1", &[]));
    records.add(5, "code 1", &[4], came_in::accepted(4, came_in::BEN, "Ben"));
    records.add(9, "Ben", &[4], cover("Mine", "lakes", &[10]));
    assert_eq!(
        records.title_and_description(),
        Some(said("Thesis", "rivers")),
        "not confirmed"
    );
    records.add(6, "Ana", &[4], came_in::confirmed(4, 5));
    assert_eq!(records.title_and_description(), Some(said("Thesis", "lakes")));
    // Of two that didn't know of each other, the one with the lower id; whoever knew both comes after them.
    records.add(8, "Ana", &[10], cover("Thesis 2", "seas", &[10]));
    assert_eq!(records.title_and_description(), Some(said("Thesis 2", "seas")));
    records.add(20, "Ben", &[4], cover("Mine", "ponds", &[8, 9]));
    assert_eq!(records.title_and_description(), Some(said("Thesis 2", "ponds")));
    // Nobody else has what Ben's builds on: no device goes by it, and none waits.
    records.add(3, "Ben", &[99], cover("Mine", "seas", &[8, 9, 20]));
    assert_eq!(records.title_and_description(), Some(said("Thesis 2", "ponds")));
    // The owner's title replaces that of an earlier one also when another's cover stands between them.
    records.add(30, "Ana", &[10], cover("Thesis 3", "ponds", &[20]));
    assert_eq!(records.title_and_description(), Some(said("Thesis 3", "ponds")));
    records.add(7, "Stranger", &[20], cover("Bad", "words", &[20]));
    assert_eq!(records.title_and_description(), Some(said("Thesis 3", "ponds")));
}

#[test]
fn who_only_looks_sets_no_cover() {
    let mut records = Records::of_anas_document();
    records.add(3, "Ana", &[2], cover("Thesis", "rivers", &[]));
    records.add(4, "Ana", &[3], came_in::invited("Ben", Role::Viewer, "code 1", &[]));
    records.add(5, "code 1", &[4], came_in::accepted(4, came_in::BEN, "Ben"));
    records.add(6, "Ana", &[4], came_in::confirmed(4, 5));
    records.add(7, "Ben", &[3], cover("Thesis", "lakes", &[3]));
    assert_eq!(records.title_and_description(), Some(said("Thesis", "rivers")));
}

#[test]
fn of_a_users_devices_so_many_count_and_of_a_strangers_none() {
    let mut records = Records::of_anas_document();
    let named = |device: u8| PeopleChange::DeviceNamed {
        device: [device; 32],
        receiving: PublicKey(vec![device]),
    };
    records.add(3, "Ana", &[2], named(1));
    records.add(4, "Ana", &[3], named(1));
    records.add(5, "Stranger", &[3], named(2));
    let devices = |records: &Records| -> Vec<(AuthorId, usize)> {
        let people = records.people();
        let devices = people.devices(&records.0);
        devices
            .into_iter()
            .map(|(user, devices)| (user, devices.len()))
            .collect()
    };
    assert_eq!(devices(&records), [(ANA, 1)]);
    let people = records.people();
    assert_eq!(people.devices(&records.0)[&ANA], [([1; 32], &PublicKey(vec![1]))]);
    for device in 10..60 {
        records.add(device, "Ana", &[2], named(device));
    }
    assert_eq!(devices(&records), [(ANA, DEVICES_OF_A_USER)]);
    let people = records.people();
    let numbers: Vec<u8> = people.devices(&records.0)[&ANA]
        .iter()
        .map(|(device, _)| device[0])
        .collect();
    assert_eq!(
        numbers,
        [vec![1], (10..41).collect()].concat(),
        "those of the lowest ids"
    );
    records.add(6, "Ana", &[99], named(9));
    assert_eq!(devices(&records), [(ANA, DEVICES_OF_A_USER)]);
    let people = records.people();
    assert!(!people.devices(&records.0)[&ANA].contains(&([9; 32], &PublicKey(vec![9]))));
}

#[test]
fn what_a_document_is_called_reaches_no_log() {
    let said = format!("{:?}", cover("Thesis", "rivers", &[]));
    assert_eq!(said, "CoverSet");
    let PeopleChange::CoverSet { cover, .. } = cover("Thesis", "rivers", &[]) else {
        unreachable!("made just now");
    };
    let said = format!("{cover:?}");
    assert!(!said.contains("Thesis") && !said.contains("rivers"), "{said}");
    assert!(said.contains("Composes"), "{said}");
}

/// A later version has more apps. Were its cover no record here, whoever changes the description with this version would take the kind
/// away, and a document this version can't show would be gone from its list (D3277).
#[test]
fn a_cover_keeps_an_app_this_version_does_not_know() {
    let record = |app| PeopleRecord {
        signer: PublicKey(vec![1; 97]),
        knew: [].into(),
        change: PeopleChange::CoverSet {
            cover: Cover {
                title: "Thesis".to_owned(),
                description: String::new(),
                keywords: Vec::new(),
                app,
                created: 7,
            },
            replaces: [].into(),
        },
    };
    let apps = [
        (1, DocumentApp::Composes),
        (2, DocumentApp::Computes),
        (3, DocumentApp::Creates),
        (0, DocumentApp::Unknown(0)),
        (200, DocumentApp::Unknown(200)),
    ];
    for (number, app) in apps {
        assert_eq!((DocumentApp::from(number), u8::from(app)), (app, number));
        let bytes = record(app).to_bytes();
        assert_eq!(PeopleRecord::of_bytes(&bytes), Some(record(app)));
        // The app's one byte is the only one that differs, whatever it is.
        let texts = record(DocumentApp::Composes).to_bytes();
        let differing = bytes.iter().zip(&texts).filter(|(one, other)| one != other);
        assert_eq!(
            (bytes.len(), differing.count()),
            (texts.len(), usize::from(number != 1))
        );
    }
}

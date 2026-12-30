//! How long working out the epochs of a document takes (D3264): `cargo run --release -p claudia-core --example epochs`. Everybody
//! was invited, got the keys of the epoch there was, came in and was confirmed, and each time an epoch began.

#![expect(clippy::print_stdout, reason = "its output is what it is for")]

use std::collections::BTreeMap;
use std::time::Instant;

use claudia_core::people::{Epochs, People, PeopleChange, PeopleRecord, PublicKey, PublicKeys, Role};
use claudia_core::replication::{AuthorId, Dot, OpeningId};
use claudia_core::storage::{EpochKeysHash, KeySlotHash, PeopleRecordId};

fn main() {
    println!(
        "{:>6} {:>8} {:>7} {:>12} {:>12}",
        "users", "records", "epochs", "people", "epochs"
    );
    for users in [10, 30, 100] {
        let records = document_of(users);
        let start = Instant::now();
        let people = People::of(id(1), &records);
        let listed = start.elapsed();
        let start = Instant::now();
        let epochs = people.and_then(|people| Epochs::of(&people, &records));
        let begun = epochs.map_or(0, |epochs| epochs.iter().count());
        let worked_out = start.elapsed();
        println!(
            "{users:>6} {:>8} {begun:>7} {listed:>12.1?} {worked_out:>12.1?}",
            records.len()
        );
    }
}

/// The records of a document with `users` users beside its owner.
fn document_of(users: u32) -> BTreeMap<PeopleRecordId, PeopleRecord> {
    let mut records = Records::default();
    let document = Dot {
        opening: OpeningId::from_random(1),
        counter: 1,
    };
    let founded = PeopleChange::Founded {
        document,
        user: AuthorId(0),
        name: "Ana".to_owned(),
        keys: keys(0),
    };
    let founded = records.add(0, None, founded);
    let mut epoch = records.add(0, Some(founded), begun(None));
    for user in 1..=users {
        let code = 10_000 + user;
        let invited = PeopleChange::Invited {
            name: user.to_string(),
            compared_name: user.to_string(),
            role: Role::Editor,
            user: None,
            keys: keys(code),
            key_slot: KeySlotHash([0; 32]),
            locator: [0; 32],
            replaces: [].into(),
            opens: [].into(),
        };
        let invitation = records.add(0, Some(epoch), invited);
        let shared = records.add(
            0,
            Some(invitation),
            PeopleChange::EpochShared {
                epoch,
                keys: EpochKeysHash([0; 32]),
                marks: [0; 32],
            },
        );
        let accepted = PeopleChange::Accepted {
            invitation,
            user: AuthorId(user.into()),
            keys: keys(user),
            key_slot: KeySlotHash([0; 32]),
            proof: Vec::new(),
            own_entries: [].into(),
        };
        let acceptance = records.add(code, Some(invitation), accepted);
        let confirmed = PeopleChange::Confirmed {
            invitation,
            acceptance,
            locks_until: BTreeMap::new(),
        };
        let confirmed = records.add(0, Some(shared), confirmed);
        epoch = records.add(0, Some(confirmed), begun(Some(epoch)));
    }
    records.0
}

/// The records so far.
#[derive(Default)]
struct Records(BTreeMap<PeopleRecordId, PeopleRecord>);

impl Records {
    /// Adds a record signed by `signer`, which builds on `knew`, and gives its id.
    fn add(&mut self, signer: u32, knew: Option<PeopleRecordId>, change: PeopleChange) -> PeopleRecordId {
        let id = id(self.0.len() + 1);
        let record = PeopleRecord {
            signer: keys(signer).signing,
            knew: knew.into_iter().collect(),
            change,
        };
        self.0.insert(id, record);
        id
    }
}

fn begun(follows: Option<PeopleRecordId>) -> PeopleChange {
    PeopleChange::EpochBegun {
        follows: follows.into_iter().collect(),
        key_hashes: [[0; 32]; 4],
        access_key_hash: [0; 32],
        keys: EpochKeysHash([0; 32]),
        marks: [0; 32],
    }
}

fn id(number: usize) -> PeopleRecordId {
    let mut id = [0; 32];
    id[..8].copy_from_slice(&number.to_be_bytes());
    PeopleRecordId(id)
}

fn keys(whose: u32) -> PublicKeys {
    // As long as those of P-384.
    let key = |kind: u8| PublicKey([&whose.to_be_bytes()[..], &[kind; 93]].concat());
    PublicKeys {
        signing: key(1),
        receiving: key(2),
    }
}

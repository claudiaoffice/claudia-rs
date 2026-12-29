//! A whole document with several people, their real keys and what is sealed for them, kept in any order. What a device will do as the
//! people of a document change (Taiga #1226) is done here by hand.

use claudia_core::people::{EpochForWriting, Epochs, People, PeopleChange, PeopleRecord, PublicKeys, Role, ToDecide};
use claudia_core::storage::KeySlotHash;
use claudia_encrypt::{
    AccessKey, KeyHolder, PUBLIC_KEY, ReceivingKeyPair, ReceivingPublicKey, Secret, SignedKind, compared_name,
};

use super::*;
use crate::people_records;

/// Somebody's keys, or those of an invitation.
struct Keys {
    signing: SigningKeyPair,
    receiving: ReceivingKeyPair,
    secret: Secret,
    public: PublicKeys,
    /// The pair of the invitation they came in by, which they need until they are confirmed.
    came_in_by: Option<ReceivingKeyPair>,
}

impl Keys {
    fn draw() -> Self {
        let (signing, receiving) = (SigningKeyPair::draw().unwrap(), ReceivingKeyPair::draw().unwrap());
        let public = people_records::public_keys(&signing, &receiving).unwrap();
        Self {
            signing,
            receiving,
            secret: Secret::new(claudia_encrypt::random::bytes().unwrap()),
            public,
            came_in_by: None,
        }
    }

    fn user(&self) -> AuthorId {
        people_records::user_of(&self.public.signing)
    }

    fn pair(&self) -> ReceivingKeyPair {
        copy_of(&self.receiving)
    }
}

fn copy_of(pair: &ReceivingKeyPair) -> ReceivingKeyPair {
    ReceivingKeyPair::of_private(&pair.private()).unwrap()
}

/// Everybody's keys, whatever copy of the document they are looking at.
#[derive(Default)]
struct Everybody {
    people: BTreeMap<String, Keys>,
    /// The keys of each person's last code.
    codes: BTreeMap<String, Keys>,
}

/// The people part of one copy of the document.
#[derive(Clone, Default)]
struct Copy {
    lines: Vec<Vec<u8>>,
    records: Vec<Vec<u8>>,
}

impl Copy {
    /// What somebody who has `own` reads of it.
    fn read_with(&self, own: &OwnKeys) -> ReadPeople {
        let kept = KeptBytes {
            epoch_keys: &self.lines,
            records: &self.records,
        };
        ReadPeople::of(thesis(), own, kept)
    }

    fn meets(&mut self, other: &mut Self) {
        for (mine, theirs) in [
            (&mut self.lines, &mut other.lines),
            (&mut self.records, &mut other.records),
        ] {
            let all: BTreeSet<Vec<u8>> = mine.iter().chain(theirs.iter()).cloned().collect();
            *mine = all.into_iter().collect();
            theirs.clone_from(mine);
        }
    }

    fn add(&mut self, record: &PeopleRecord, signer: &SigningKeyPair, epochs: &[(Option<PeopleRecordId>, &EpochKeys)]) {
        let content = people_records::signed(record, signer).unwrap();
        self.records
            .push(seal_people_record(thesis(), &content, epochs).unwrap());
    }
}

/// What somebody read, and what follows from it.
struct Seen {
    read: ReadPeople,
    people: People,
    epochs: Epochs,
    held: BTreeSet<PeopleRecordId>,
}

impl Seen {
    fn of(read: ReadPeople) -> Self {
        let founding = read
            .records
            .iter()
            .find(|(_, record)| matches!(record.change, PeopleChange::Founded { .. }));
        let people = People::of(*founding.unwrap().0, &read.records).unwrap();
        let epochs = Epochs::of(&people, &read.records).unwrap();
        let held = read.keys.held(&read.records);
        Self {
            read,
            people,
            epochs,
            held,
        }
    }

    /// The epochs a record made now is sealed for: all that no other follows.
    fn newest(&self) -> Vec<(Option<PeopleRecordId>, &EpochKeys)> {
        let newest = self.epochs.to_follow(&self.held);
        newest
            .into_iter()
            .map(|id| (Some(id), self.read.keys.of(id).unwrap()))
            .collect()
    }
}

impl Everybody {
    fn own(&self, name: &str) -> OwnKeys {
        let keys = &self.people[name];
        let came_in_by = keys.came_in_by.iter().map(copy_of);
        let receiving = std::iter::once(keys.pair()).chain(came_in_by).collect();
        OwnKeys {
            secret: Secret::new(*keys.secret.bytes()),
            receiving,
        }
    }

    fn sees(&self, copy: &Copy, name: &str) -> Seen {
        Seen::of(copy.read_with(&self.own(name)))
    }

    /// Ana's document, with its first epoch.
    fn founded() -> (Self, Copy) {
        let ana = Keys::draw();
        let mut copy = Copy::default();
        let keys = EpochKeys::draw().unwrap();
        let founded = PeopleRecord {
            signer: ana.public.signing.clone(),
            knew: BTreeSet::new(),
            change: PeopleChange::Founded {
                document: Dot {
                    opening: OpeningId::from_random(1),
                    counter: 1,
                },
                user: ana.user(),
                name: "Ana".to_owned(),
                keys: ana.public.clone(),
            },
        };
        copy.add(&founded, &ana.signing, &[(None, &keys)]);
        let first = people_records::id_of(&people_records::signed(&founded, &ana.signing).unwrap());
        // Signed anew, it would be another record.
        let first = copy
            .records
            .first()
            .and_then(|bytes| read_people_record(bytes))
            .map_or(first, |clear| clear.id);
        let access_key = AccessKey::draw().unwrap();
        let new = NewEpoch {
            follows: &[],
            access_key: &access_key,
            devices: &[],
        };
        let line = EpochKeysLine::of(&keys, &[(KeyHolder::Own(&ana.secret), &keys)], Some(new));
        let line = line.unwrap().unwrap().to_bytes();
        let begun = PeopleRecord {
            signer: ana.public.signing.clone(),
            knew: [first].into(),
            change: PeopleChange::EpochBegun {
                follows: BTreeSet::new(),
                key_hashes: keys.hashes().unwrap().0,
                access_key_hash: access_key.hash(),
                keys: hash_of_line(&line),
            },
        };
        copy.add(&begun, &ana.signing, &[(None, &keys)]);
        copy.lines.push(line);
        let mut everybody = Self::default();
        everybody.people.insert("Ana".to_owned(), ana);
        (everybody, copy)
    }

    /// `name` does what is to be done so that they can write, and everybody read, in `copy`. The epoch they then write with, if they can.
    fn settles(&self, copy: &mut Copy, name: &str) -> Option<PeopleRecordId> {
        let keys = &self.people[name];
        for _ in 0..10 {
            let seen = self.sees(copy, name);
            let writes = seen.epochs.for_writing(keys.user(), &seen.held)?;
            let does = match writes {
                EpochForWriting::Use(epoch) => match seen.epochs.to_give(keys.user(), &seen.held) {
                    None => return Some(epoch),
                    Some(gives) => gives,
                },
                does => does,
            };
            let knew = seen.people.owners_heads().clone();
            let signer = keys.public.signing.clone();
            let receiving = |holders: &claudia_core::people::KeyHolders| -> Vec<(ReceivingPublicKey, claudia_core::people::EpochAccess)> {
                let key = |keys: &PublicKeys| ReceivingPublicKey(<[u8; PUBLIC_KEY]>::try_from(keys.receiving.0.as_slice()).unwrap());
                holders.iter().map(|(keys, access)| (key(keys), *access)).collect()
            };
            let entries_of = |epoch: &EpochKeys,
                              holders: &[(ReceivingPublicKey, claudia_core::people::EpochAccess)],
                              new: Option<NewEpoch<'_>>| {
                let viewers = epoch.for_viewer();
                let holders: Vec<_> = (holders.iter())
                    .map(|(key, access)| {
                        let all = *access == claudia_core::people::EpochAccess::Everything;
                        (KeyHolder::Receiving(key), if all { epoch } else { &viewers })
                    })
                    .collect();
                EpochKeysLine::of(epoch, &holders, new).unwrap().unwrap().to_bytes()
            };
            match does {
                EpochForWriting::Use(_) => unreachable!("handled above"),
                EpochForWriting::Share { epoch, with } => {
                    let line = entries_of(seen.read.keys.of(epoch).unwrap(), &receiving(&with), None);
                    let change = PeopleChange::EpochShared {
                        epoch,
                        keys: hash_of_line(&line),
                    };
                    copy.lines.push(line);
                    copy.add(&PeopleRecord { signer, knew, change }, &keys.signing, &seen.newest());
                }
                EpochForWriting::Begin(follows) => {
                    let epoch = EpochKeys::draw().unwrap();
                    let access_key = AccessKey::draw().unwrap();
                    let older: Vec<_> = follows.iter().map(|&id| seen.read.keys.of(id).unwrap()).collect();
                    let new = NewEpoch {
                        follows: &older,
                        access_key: &access_key,
                        devices: &[],
                    };
                    let line = entries_of(&epoch, &receiving(seen.epochs.key_holders()), Some(new));
                    let change = PeopleChange::EpochBegun {
                        follows: follows.clone(),
                        key_hashes: epoch.hashes().unwrap().0,
                        access_key_hash: access_key.hash(),
                        keys: hash_of_line(&line),
                    };
                    copy.lines.push(line);
                    let readers: Vec<_> = follows.iter().copied().map(Some).zip(older.iter().copied()).collect();
                    copy.add(&PeopleRecord { signer, knew, change }, &keys.signing, &readers);
                }
            }
        }
        panic!("it settles");
    }

    /// Ana invites `name` as `role`, in place of whoever came in under it before.
    fn invites(&mut self, copy: &mut Copy, name: &str, role: Role) {
        let (code, ana) = (Keys::draw(), self.sees(copy, "Ana"));
        let before = ana
            .people
            .replaceable(&compared_name(name))
            .map(|(_, before)| before.clone());
        let confirmed = ana.read.records.iter().filter(
            |(_, record)| matches!(&record.change, PeopleChange::Invited { name: invited, .. } if invited == name),
        );
        let replaces = before.unwrap_or_else(|| confirmed.map(|(id, _)| *id).collect());
        let record = PeopleRecord {
            signer: self.people["Ana"].public.signing.clone(),
            knew: ana.people.owners_heads().clone(),
            change: PeopleChange::Invited {
                name: name.to_owned(),
                compared_name: compared_name(name),
                role,
                user: None,
                keys: code.public.clone(),
                key_slot: KeySlotHash(sha256(code.secret.bytes())),
                locator: sha256(&code.public.signing.0),
                replaces,
            },
        };
        copy.add(&record, &self.people["Ana"].signing, &ana.newest());
        self.codes.insert(name.to_owned(), code);
        self.settles(copy, "Ana");
    }

    /// `name` comes in with their last code, with new keys, if it lets them in.
    fn comes_in(&mut self, copy: &mut Copy, name: &str) {
        let Some(code) = self.codes.get(name) else { return };
        let with_the_code = OwnKeys {
            secret: Secret::new(*code.secret.bytes()),
            receiving: vec![code.pair()],
        };
        let seen = Seen::of(copy.read_with(&with_the_code));
        let locator = sha256(&code.public.signing.0);
        let Some(claudia_core::people::CodeState::Open(invitation)) = seen.people.code(&locator) else {
            return;
        };
        let mut new = Keys::draw();
        new.came_in_by = Some(code.pair());
        for (epoch, keys) in seen.newest() {
            let hashes = seen.epochs.get(epoch.unwrap()).unwrap().key_hashes;
            let line = EpochKeysLine::for_oneself(claudia_encrypt::EpochKeyHashes(hashes), keys, &new.secret);
            copy.lines.push(line.unwrap().to_bytes());
        }
        let record = PeopleRecord {
            signer: code.public.signing.clone(),
            knew: [invitation].into(),
            change: PeopleChange::Accepted {
                invitation,
                user: new.user(),
                keys: new.public.clone(),
                key_slot: KeySlotHash(sha256(new.secret.bytes())),
                proof: new
                    .signing
                    .sign(SignedKind::Acceptance, &invitation.0)
                    .unwrap()
                    .to_vec(),
            },
        };
        copy.add(&record, &code.signing, &seen.newest());
        self.people.insert(name.to_owned(), new);
        let alone = OwnKeys {
            secret: self.own(name).secret,
            receiving: Vec::new(),
        };
        let read = copy.read_with(&alone);
        assert_eq!(
            read.records.len(),
            copy.records.len(),
            "their own secret opens all there is"
        );
    }

    /// Ana's device says who came in.
    fn decides(&self, copy: &mut Copy) {
        loop {
            let seen = self.sees(copy, "Ana");
            let Some(decide) = seen.people.to_decide().first().cloned() else {
                break;
            };
            let change = match decide {
                ToDecide::Confirm {
                    invitation, acceptance, ..
                } => PeopleChange::Confirmed {
                    invitation,
                    acceptance,
                    locks_until: BTreeMap::new(),
                },
                ToDecide::Void(invitations) => PeopleChange::Voided { invitations },
            };
            let record = PeopleRecord {
                signer: self.people["Ana"].public.signing.clone(),
                knew: seen.people.owners_heads().clone(),
                change,
            };
            copy.add(&record, &self.people["Ana"].signing, &seen.newest());
        }
        self.settles(copy, "Ana");
    }

    /// Checks that everybody who counts reads all of `copy`, and that who is out can't open what is written with now.
    fn check(&self, copy: &Copy) {
        let anas = self.sees(copy, "Ana");
        assert!(anas.read.to_drop.is_empty());
        assert_eq!(anas.read.records.len(), copy.records.len(), "Ana reads every record");
        let now = anas.epochs.for_writing(self.people["Ana"].user(), &anas.held);
        let Some(EpochForWriting::Use(now)) = now else {
            panic!("there is one to write with: {now:?}");
        };
        for (name, keys) in &self.people {
            let read = copy.read_with(&self.own(name));
            let counts = anas.people.user(keys.user()).filter(|user| user.confirmed);
            let Some(user) = counts else {
                assert!(
                    anas.people.out(keys.user()).is_none() || read.keys.of(now).is_none(),
                    "{name} is out"
                );
                continue;
            };
            assert_eq!(read.records, anas.read.records, "{name}");
            assert!(read.keys.epochs().eq(anas.read.keys.epochs()), "{name}");
            let opens_steps = read.keys.of(now).unwrap().hashes().is_some();
            assert_eq!(opens_steps, user.role != Role::Viewer, "{name}");
            assert_eq!(read.keys.access_key(now), anas.read.keys.access_key(now));
            assert!(read.keys.access_key(now).is_some());
        }
    }
}

/// Must not break: E18.9. The key risk of an epoch's keys: somebody who counts can't read, or somebody who is out can.
#[test]
fn must_not_break_who_counts_reads_everything_and_who_is_out_nothing_new() {
    let (mut everybody, mut copy) = Everybody::founded();
    everybody.check(&copy);
    everybody.invites(&mut copy, "Ben", Role::Editor);
    everybody.comes_in(&mut copy, "Ben");
    let ben = &everybody.people["Ben"];
    let seen = everybody.sees(&copy, "Ben");
    assert!(
        matches!(
            seen.epochs.for_writing(ben.user(), &seen.held),
            Some(EpochForWriting::Use(_))
        ),
        "at once"
    );
    everybody.decides(&mut copy);
    everybody.check(&copy);
    everybody.invites(&mut copy, "Carla", Role::Viewer);
    everybody.comes_in(&mut copy, "Carla");
    everybody.decides(&mut copy);
    everybody.check(&copy);

    // A new code for Ben: the one of before is out, and can read that he is, and nothing after it.
    let before = everybody.own("Ben");
    let was = everybody.people["Ben"].user();
    let records = copy.records.len();
    everybody.invites(&mut copy, "Ben", Role::Editor);
    let read = Seen::of(copy.read_with(&before));
    assert!(read.people.out(was).is_some());
    // The new code, and the epoch begun for it.
    assert_eq!(read.read.records.len(), records + 2);
    let ana = everybody.sees(&copy, "Ana");
    let now = everybody.settles(&mut copy, "Ana").unwrap();
    assert!(ana.held.contains(&now) && !read.held.contains(&now));
    assert!(read.read.keys.access_key(now).is_none());
    everybody.comes_in(&mut copy, "Ben");
    everybody.decides(&mut copy);
    everybody.check(&copy);
}

/// The example of D3276: Ana's laptop and her desktop change the people apart, and both begin an epoch.
#[test]
fn epochs_begun_apart_come_together_so_that_everybody_reads_both() {
    let (mut everybody, mut laptop) = Everybody::founded();
    for name in ["Ben", "Carol"] {
        everybody.invites(&mut laptop, name, Role::Editor);
        everybody.comes_in(&mut laptop, name);
        everybody.decides(&mut laptop);
    }
    everybody.invites(&mut laptop, "Dave", Role::Editor);
    everybody.comes_in(&mut laptop, "Dave");
    let mut desktop = laptop.clone();
    everybody.decides(&mut desktop);
    everybody.invites(&mut laptop, "Ben", Role::Editor);
    laptop.meets(&mut desktop);
    for name in ["Dave", "Carol", "Ana", "Dave"] {
        everybody.settles(&mut laptop, name);
    }
    everybody.check(&laptop);
}

/// Lines that no record names are not tried with a key pair, and what somebody sealed again is dropped.
#[test]
fn what_is_false_keeps_nobody_from_reading() {
    let (mut everybody, mut copy) = Everybody::founded();
    everybody.invites(&mut copy, "Ben", Role::Editor);
    everybody.comes_in(&mut copy, "Ben");
    everybody.decides(&mut copy);
    let honest = everybody.sees(&copy, "Ben");
    let (epoch, keys) = honest.newest()[0];
    let junk = EpochKeys::draw().unwrap();
    let ben = everybody.people["Ben"].receiving.public().unwrap();
    let line = EpochKeysLine::of(&junk, &[(KeyHolder::Receiving(&ben), &junk)], None)
        .unwrap()
        .unwrap();
    // It says to give the keys of the epoch, and gives others.
    let mut false_line = line.to_bytes();
    false_line[1..129].copy_from_slice(keys.hashes().unwrap().0.as_flattened());
    let epochs = |epoch: PeopleRecordId| honest.read.keys.of(epoch);
    let last = copy.records.last().unwrap();
    let OpenedRecord::Record(signed) = open_people_record(thesis(), last, epochs, []) else {
        panic!("Ben reads it");
    };
    let again = seal_people_record(thesis(), &signed, &[(epoch, keys)]).unwrap();
    let no_record = seal_people_record(thesis(), b"no record", &[(epoch, keys)]).unwrap();
    let mut broken = again.clone();
    *broken.last_mut().unwrap() ^= 1;
    copy.lines.splice(0..0, [line.to_bytes(), false_line, vec![1, 2, 3]]);
    copy.records.splice(0..0, [again.clone(), broken.clone(), no_record]);
    let seen = everybody.sees(&copy, "Ben");
    assert_eq!((&seen.read.records, &seen.held), (&honest.read.records, &honest.held));
    assert_eq!(
        seen.read.to_drop.len(),
        2,
        "the broken one, and one of the two of the same record"
    );
    assert!(seen.read.to_drop.contains(&sha256(&broken)));
}

/// An editor's changed claudia begins an epoch whose keys don't open the one it says to follow: nobody is to write with it.
#[test]
fn an_epoch_whose_keys_don_t_open_the_one_before_is_not_held() {
    let (mut everybody, mut copy) = Everybody::founded();
    everybody.invites(&mut copy, "Ben", Role::Editor);
    let seen = everybody.sees(&copy, "Ana");
    let ana = &everybody.people["Ana"];
    let code = everybody.codes["Ben"].receiving.public().unwrap();
    let (keys, access_key) = (EpochKeys::draw().unwrap(), AccessKey::draw().unwrap());
    let new = NewEpoch {
        follows: &[],
        access_key: &access_key,
        devices: &[],
    };
    let line = EpochKeysLine::of(
        &keys,
        &[
            (KeyHolder::Own(&ana.secret), &keys),
            (KeyHolder::Receiving(&code), &keys),
        ],
        Some(new),
    );
    let line = line.unwrap().unwrap().to_bytes();
    let change = PeopleChange::EpochBegun {
        follows: seen.held.clone(),
        key_hashes: keys.hashes().unwrap().0,
        access_key_hash: [0; 32],
        keys: hash_of_line(&line),
    };
    let record = PeopleRecord {
        signer: ana.public.signing.clone(),
        knew: seen.people.owners_heads().clone(),
        change,
    };
    copy.add(&record, &ana.signing, &seen.newest());
    copy.lines.push(line);
    let with_the_code = OwnKeys {
        secret: Secret::new([0; 32]),
        receiving: vec![everybody.codes["Ben"].pair()],
    };
    for read in [copy.read_with(&everybody.own("Ana")), copy.read_with(&with_the_code)] {
        assert_eq!(read.keys.epochs().count(), 2);
        let access_keys = read
            .keys
            .epochs()
            .filter(|&epoch| read.keys.access_key(epoch).is_some());
        assert_eq!(access_keys.count(), 1, "the other isn't the one its record says");
    }
    // Without the line that has the first epoch's keys, Ben has only the false one's.
    let first = copy.lines.clone();
    copy.lines
        .retain(|line| EpochKeysLine::of_bytes(line).unwrap().hashes == keys.hashes().unwrap());
    let read = copy.read_with(&with_the_code);
    assert_eq!(
        (read.keys.epochs().count(), read.records.len()),
        (0, 0),
        "nothing here opens a record"
    );
    assert_eq!(first.len(), 3);
}

/// Lines come one by one, and a newer epoch's gives the keys of the older ones too.
#[test]
fn the_keys_of_an_older_epoch_are_here_before_its_own_line_is() {
    let (mut everybody, mut copy) = Everybody::founded();
    let first = copy.lines.clone();
    everybody.invites(&mut copy, "Ben", Role::Editor);
    everybody.comes_in(&mut copy, "Ben");
    everybody.decides(&mut copy);
    let all = everybody.sees(&copy, "Ben");
    let ben = everybody.own("Ben");
    let whole = copy.clone();
    // Only the newest epoch's line, by which Ben gets all others.
    let now = everybody.settles(&mut copy, "Ben").unwrap();
    let hashes = all.epochs.get(now).unwrap().key_hashes;
    let (records, lines) = (whole.records, whole.lines);
    copy.lines = lines
        .into_iter()
        .filter(|line| EpochKeysLine::of_bytes(line).unwrap().hashes.0 == hashes)
        .collect();
    copy.lines.extend(
        EpochKeysLine::for_oneself(
            claudia_encrypt::EpochKeyHashes(hashes),
            all.read.keys.of(now).unwrap(),
            &ben.secret,
        )
        .map(|line| line.to_bytes()),
    );
    copy.records = records;
    assert!(!copy.lines.iter().any(|line| first.contains(line)));
    let read = copy.read_with(&ben);
    assert!(read.keys.epochs().eq(all.read.keys.epochs()));
    assert_eq!(read.records, all.read.records);
}

/// What happens to the document.
#[derive(Debug, Clone, Copy)]
enum Happens {
    Invites(bool, bool),
    ComesIn(bool),
    Decides,
    Settles(bool),
}

fn happens() -> impl Strategy<Value = Happens> {
    prop_oneof![
        2 => (any::<bool>(), any::<bool>()).prop_map(|(ben, looks)| Happens::Invites(ben, looks)),
        3 => any::<bool>().prop_map(Happens::ComesIn),
        3 => Just(Happens::Decides),
        2 => any::<bool>().prop_map(Happens::Settles),
    ]
}

proptest! {
    // Each case is many key pairs' work.
    #![proptest_config(ProptestConfig { cases: ProptestConfig::default().cases / 8, ..ProptestConfig::default() })]

    /// Whatever happens to the people, in whatever order the lines are kept: who counts reads everything, and who is out can't open
    /// what is written with now.
    #[test]
    fn who_counts_reads_everything_in_any_order(happened in prop::collection::vec(happens(), 1..12), turned in any::<u64>()) {
        let name = |ben: bool| if ben { "Ben" } else { "Carol" };
        let (mut everybody, mut copy) = Everybody::founded();
        for one in happened {
            match one {
                Happens::Invites(ben, looks) => {
                    everybody.invites(&mut copy, name(ben), if looks { Role::Viewer } else { Role::Editor });
                }
                Happens::ComesIn(ben) => everybody.comes_in(&mut copy, name(ben)),
                Happens::Decides => everybody.decides(&mut copy),
                Happens::Settles(ben) => {
                    if everybody.people.contains_key(name(ben)) {
                        everybody.settles(&mut copy, name(ben));
                    }
                }
            }
            for kept in [&mut copy.lines, &mut copy.records] {
                kept.sort_by_key(|bytes| sha256(&[&turned.to_be_bytes()[..], bytes].concat()));
            }
        }
        everybody.decides(&mut copy);
        everybody.check(&copy);
    }
}

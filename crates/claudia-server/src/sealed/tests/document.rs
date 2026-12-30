//! A whole document with several people, their real keys and what is sealed for them, kept in any order. What a device will do as the
//! people of a document change (Taiga #1226) is done here by hand.

use claudia_core::people::{EpochForWriting, Epochs, People, PeopleChange, PeopleRecord, PublicKeys, Role, ToDecide};
use claudia_core::storage::KeySlotHash;
use claudia_encrypt::{
    AccessKey, EntryMarks, EpochKeyHashes, KeyHolder, PUBLIC_KEY, ReceivingKeyPair, ReceivingPublicKey, Secret,
    SignedKind, compared_name,
};

use super::*;
use crate::people_records;

/// What all entries are marked with here: a device draws others for each line.
const MARKS: EntryMarks = EntryMarks([6; 32]);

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
    /// Whether a new code opens no keys, as somebody's changed claudia could make it.
    codes_open_nothing: bool,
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
            .push(seal_people_record(thesis(), &content, epochs, signer).unwrap().unwrap());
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
        let epochs = Epochs::without_links(&people, &read.records, read.keys.unopened()).unwrap();
        let held = read.keys.held();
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

    /// The lines that give the keys of these epochs to whoever has `own` in their slot, by the epoch.
    fn own_entries(&self, own: &Secret, role: Role) -> BTreeMap<PeopleRecordId, Vec<u8>> {
        let line = |(epoch, keys): (Option<PeopleRecordId>, &EpochKeys)| {
            let hashes = self.epochs.get(epoch.unwrap()).unwrap().key_hashes;
            let viewers = keys.for_viewer();
            let keys = if role == Role::Viewer { &viewers } else { keys };
            let line = EpochKeysLine::for_oneself(EpochKeyHashes(hashes), keys, own);
            (epoch.unwrap(), line.unwrap().to_bytes())
        };
        self.newest().into_iter().map(line).collect()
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
        let line = EpochKeysLine::of(&keys, &[(KeyHolder::Own(&ana.secret), &keys)], &MARKS, Some(new));
        let line = line.unwrap().unwrap().to_bytes();
        let begun = PeopleRecord {
            signer: ana.public.signing.clone(),
            knew: [first].into(),
            change: PeopleChange::EpochBegun {
                follows: BTreeSet::new(),
                key_hashes: keys.hashes().unwrap().0,
                access_key_hash: access_key.hash(),
                keys: hash_of_line(&line),
                marks: MARKS.0,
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
                EpochKeysLine::of(epoch, &holders, &MARKS, new)
                    .unwrap()
                    .unwrap()
                    .to_bytes()
            };
            let sealed_for = seen.epochs.sealed_for(&does, &seen.held);
            let sealed_for: Vec<_> = (sealed_for.into_iter())
                .map(|id| (Some(id), seen.read.keys.of(id).unwrap()))
                .collect();
            match does {
                EpochForWriting::Use(_) => unreachable!("handled above"),
                EpochForWriting::Share { epoch, with } => {
                    let line = entries_of(seen.read.keys.of(epoch).unwrap(), &receiving(&with), None);
                    let change = PeopleChange::EpochShared {
                        epoch,
                        keys: hash_of_line(&line),
                        marks: MARKS.0,
                    };
                    copy.lines.push(line);
                    copy.add(&PeopleRecord { signer, knew, change }, &keys.signing, &sealed_for);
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
                        marks: MARKS.0,
                    };
                    copy.lines.push(line);
                    copy.add(&PeopleRecord { signer, knew, change }, &keys.signing, &sealed_for);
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
        let mut lines = ana.own_entries(&code.secret, role);
        if self.codes_open_nothing {
            lines.clear();
        }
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
                opens: lines.iter().map(|(epoch, line)| (*epoch, hash_of_line(line))).collect(),
            },
        };
        copy.lines.extend(lines.into_values());
        copy.add(&record, &self.people["Ana"].signing, &ana.newest());
        self.settles(copy, "Ana");
        self.codes.insert(name.to_owned(), code);
    }

    /// `name` comes in with their last code, with new keys, if it lets them in.
    fn comes_in(&mut self, copy: &mut Copy, name: &str) {
        let Some(code) = self.codes.get(name) else { return };
        let with_the_code = OwnKeys {
            secret: Secret::new(*code.secret.bytes()),
            receiving: vec![code.pair()],
        };
        let read = copy.read_with(&with_the_code);
        if read.records.is_empty() {
            // The invitation was made on another device.
            return;
        }
        let seen = Seen::of(read);
        let locator = sha256(&code.public.signing.0);
        let Some(claudia_core::people::CodeState::Open(invitation)) = seen.people.code(&locator) else {
            return;
        };
        let mut new = Keys::draw();
        new.came_in_by = Some(code.pair());
        let lines = seen.own_entries(&new.secret, Role::Editor);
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
                own_entries: lines.values().map(|line| hash_of_line(line)).collect(),
            },
        };
        copy.lines.extend(lines.into_values());
        copy.add(&record, &code.signing, &seen.newest());
        self.people.insert(name.to_owned(), new);
        let alone = OwnKeys {
            secret: self.own(name).secret,
            receiving: Vec::new(),
        };
        let read = copy.read_with(&alone);
        assert_eq!(
            read.records.len(),
            seen.read.records.len() + 1,
            "their own secret opens all the code did"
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
            assert!(read.records == anas.read.records, "{name} reads other records");
            assert!(read.keys.epochs().eq(anas.read.keys.epochs()), "{name}");
            for epoch in read.keys.epochs() {
                let opens_steps = read.keys.of(epoch).unwrap().hashes().is_some();
                assert_eq!(opens_steps, user.role != Role::Viewer, "{name}");
            }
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
    let line = EpochKeysLine::of(&junk, &[(KeyHolder::Receiving(&ben), &junk)], &MARKS, None)
        .unwrap()
        .unwrap();
    // It says to give the keys of the epoch, and gives others.
    let mut false_line = line.to_bytes();
    false_line[1..129].copy_from_slice(keys.hashes().unwrap().0.as_flattened());
    let epochs = |epoch: PeopleRecordId| honest.read.keys.of(epoch);
    let last = copy.records.last().unwrap();
    let OpenedRecord::Record(opened) = open_people_record(thesis(), last, epochs, []) else {
        panic!("Ben reads it");
    };
    // It was Ana's, whose device can seal it again; Ben's can't.
    let ana = &everybody.people["Ana"].signing;
    let bens = &everybody.people["Ben"].signing;
    let seal = |signed: &[u8], signer| {
        seal_people_record(thesis(), signed, &[(epoch, keys)], signer)
            .unwrap()
            .unwrap()
    };
    let again = seal(&opened.signed, ana);
    let not_his = seal(&opened.signed, bens);
    let no_record = seal(b"no record", bens);
    let mut falsely_signed = opened.signed.to_vec();
    falsely_signed[0] ^= 1;
    let falsely_signed = seal(&falsely_signed, ana);
    let mut broken = again.clone();
    *broken.last_mut().unwrap() ^= 1;
    copy.lines.splice(0..0, [line.to_bytes(), false_line, vec![1, 2, 3]]);
    copy.records.splice(
        0..0,
        [
            again.clone(),
            broken.clone(),
            no_record,
            not_his.clone(),
            falsely_signed.clone(),
        ],
    );
    let seen = everybody.sees(&copy, "Ben");
    assert_eq!((&seen.read.records, &seen.held), (&honest.read.records, &honest.held));
    let dropped = &seen.read.to_drop;
    assert_eq!(dropped.len(), 4, "of the two of one record the other");
    assert!(
        [broken, not_his, falsely_signed]
            .iter()
            .all(|bytes| dropped.contains(&sha256(bytes)))
    );
}

/// Must not break: E18.9. The key risk of a record anybody with an old key can make: it says that the entries of a line are marked otherwise. Somebody
/// who counts then never tried the right mark, and by the records they had the keys.
#[test]
fn must_not_break_a_false_word_about_a_line_keeps_nobody_from_their_keys() {
    let (mut everybody, mut copy) = Everybody::founded();
    for name in ["Ben", "Carla"] {
        everybody.invites(&mut copy, name, Role::Viewer);
        everybody.comes_in(&mut copy, name);
        everybody.decides(&mut copy);
    }
    let honest = everybody.sees(&copy, "Ben");
    let stranger = SigningKeyPair::draw().unwrap();
    let named: Vec<_> = honest
        .read
        .records
        .values()
        .filter_map(|record| match &record.change {
            PeopleChange::EpochBegun { keys, .. } => Some(*keys),
            _ => None,
        })
        .collect();
    assert!(named.len() > 2);
    // The first epoch's people key, which every code opened.
    let old = honest
        .read
        .keys
        .epochs()
        .find(|&epoch| honest.epochs.get(epoch).unwrap().follows.is_empty());
    let old = old.unwrap();
    for keys in named {
        // Some of them are read after the honest one, whatever its hash.
        for marks in 0..8 {
            let record = PeopleRecord {
                signer: people_records::public_key(&stranger),
                knew: BTreeSet::new(),
                change: PeopleChange::EpochShared {
                    epoch: old,
                    keys,
                    marks: [marks; 32],
                },
            };
            let epochs = [(Some(old), honest.read.keys.of(old).unwrap())];
            copy.add(&record, &stranger, &epochs);
        }
    }
    for name in ["Ana", "Ben", "Carla"] {
        assert_eq!(everybody.sees(&copy, name).held, honest.held, "{name}");
    }
    // Nor do lines count as named by such a record.
    let read = everybody.sees(&copy, "Ben");
    let lines = |seen: &Seen| seen.read.named_lines(&seen.people);
    assert_eq!(lines(&read), lines(&honest));
}

/// Ben's changed claudia begins an epoch, says that it follows the first, and leaves the first one's keys out. Ana sees that, and gives
/// these to the code that lacks them.
#[test]
fn an_epoch_whose_keys_do_not_open_the_one_before_shuts_nobody_out() {
    let (mut everybody, mut copy) = Everybody::founded();
    everybody.invites(&mut copy, "Ben", Role::Editor);
    everybody.comes_in(&mut copy, "Ben");
    everybody.decides(&mut copy);
    let first = everybody.sees(&copy, "Ana").newest()[0].0.unwrap();
    // The code is here, and nothing was sealed for it yet.
    let without_the_code = copy.clone();
    everybody.codes_open_nothing = true;
    everybody.invites(&mut copy, "Dave", Role::Editor);
    let invited = copy.records.iter().find(|bytes| {
        let here = without_the_code.records.contains(bytes);
        let is_dave = |id| {
            matches!(
                everybody.sees(&copy, "Ana").read.records[&id].change,
                PeopleChange::Invited { .. }
            )
        };
        !here && is_dave(read_people_record(bytes).unwrap().id)
    });
    let invited = invited.unwrap().clone();
    copy = without_the_code;
    copy.records.push(invited);

    let seen = everybody.sees(&copy, "Ben");
    let (keys, access_key) = (EpochKeys::draw().unwrap(), AccessKey::draw().unwrap());
    let new = NewEpoch {
        follows: &[],
        access_key: &access_key,
        devices: &[],
    };
    let holders: Vec<ReceivingPublicKey> = (seen.epochs.key_holders().keys())
        .map(|keys| ReceivingPublicKey(keys.receiving.0.as_slice().try_into().unwrap()))
        .collect();
    let holders: Vec<_> = holders.iter().map(|key| (KeyHolder::Receiving(key), &keys)).collect();
    let line = EpochKeysLine::of(&keys, &holders, &MARKS, Some(new))
        .unwrap()
        .unwrap()
        .to_bytes();
    let ben = &everybody.people["Ben"];
    let record = PeopleRecord {
        signer: ben.public.signing.clone(),
        knew: seen.people.owners_heads().clone(),
        change: PeopleChange::EpochBegun {
            follows: [first].into(),
            key_hashes: keys.hashes().unwrap().0,
            access_key_hash: [0; 32],
            keys: hash_of_line(&line),
            marks: MARKS.0,
        },
    };
    copy.add(&record, &ben.signing, &seen.newest());
    let ana = everybody.sees(&copy, "Ana");
    assert!(
        ana.read.keys.epochs().eq(seen.held.iter().copied()),
        "the line is not here yet"
    );
    copy.lines.push(line);
    let ana = everybody.sees(&copy, "Ana");
    let false_one = *ana.held.difference(&seen.held).next().unwrap();
    assert_eq!(ana.read.keys.unopened()[&false_one], [first].into());
    assert!(
        ana.read.keys.access_key(false_one).is_none(),
        "it isn't the one its record says"
    );
    let gives = ana.epochs.to_give(everybody.people["Ana"].user(), &ana.held);
    assert!(matches!(gives, Some(EpochForWriting::Share { epoch, .. }) if epoch == first));
}

/// Ben may only look, and may edit from now on: he keeps his keys, and gets a second entry.
#[test]
fn who_may_edit_from_now_on_gets_the_keys_they_lacked() {
    let (mut everybody, mut copy) = Everybody::founded();
    everybody.invites(&mut copy, "Ben", Role::Viewer);
    everybody.comes_in(&mut copy, "Ben");
    everybody.decides(&mut copy);
    let looks = everybody.sees(&copy, "Ben");
    assert!(
        looks
            .read
            .keys
            .epochs()
            .all(|epoch| looks.read.keys.of(epoch).unwrap().hashes().is_none())
    );
    let ana = everybody.sees(&copy, "Ana");
    let (epoch, keys) = ana.newest()[0];
    let ben = everybody.people["Ben"].receiving.public().unwrap();
    let line = EpochKeysLine::of(keys, &[(KeyHolder::Receiving(&ben), keys)], &MARKS, None);
    let line = line.unwrap().unwrap().to_bytes();
    let record = PeopleRecord {
        signer: everybody.people["Ana"].public.signing.clone(),
        knew: ana.people.owners_heads().clone(),
        change: PeopleChange::EpochShared {
            epoch: epoch.unwrap(),
            keys: hash_of_line(&line),
            marks: MARKS.0,
        },
    };
    copy.add(&record, &everybody.people["Ana"].signing, &ana.newest());
    copy.lines.push(line);
    let edits = everybody.sees(&copy, "Ben");
    assert!(edits.read.keys.epochs().eq(ana.read.keys.epochs()));
    for epoch in edits.read.keys.epochs() {
        assert_eq!(
            edits.read.keys.of(epoch),
            ana.read.keys.of(epoch),
            "of the older ones too"
        );
    }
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
        EpochKeysLine::for_oneself(EpochKeyHashes(hashes), all.read.keys.of(now).unwrap(), &ben.secret)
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

proptest! {
    // Each case is many key pairs' work.
    #![proptest_config(ProptestConfig { cases: ProptestConfig::default().cases / 8, ..ProptestConfig::default() })]

    /// Ana's laptop and her desktop change the people apart and meet now and then. Once they have met and everybody's device did what it
    /// had to, who counts reads everything, on whichever device it was made.
    #[test]
    fn who_counts_reads_everything_that_was_done_apart(
        happened in prop::collection::vec((any::<bool>(), prop::option::weighted(0.8, happens())), 1..14),
    ) {
        let name = |ben: bool| if ben { "Ben" } else { "Carol" };
        let (mut everybody, mut laptop) = Everybody::founded();
        let mut desktop = laptop.clone();
        for (on_laptop, one) in happened {
            let copy = if on_laptop { &mut laptop } else { &mut desktop };
            match one {
                None => laptop.meets(&mut desktop),
                Some(Happens::Invites(ben, looks)) => {
                    everybody.invites(copy, name(ben), if looks { Role::Viewer } else { Role::Editor });
                }
                Some(Happens::ComesIn(ben)) => everybody.comes_in(copy, name(ben)),
                Some(Happens::Decides) => everybody.decides(copy),
                Some(Happens::Settles(_)) => {
                    everybody.settles(copy, "Ana");
                }
            }
        }
        laptop.meets(&mut desktop);
        everybody.decides(&mut laptop);
        everybody.check(&laptop);
    }
}

proptest! {
    // Each case reads the document some hundred times.
    #![proptest_config(ProptestConfig { cases: ProptestConfig::default().cases / 32, ..ProptestConfig::default() })]

    /// Lines and records arrive a few at a time, among sealings somebody without keys cut an epoch out of, and what is to be dropped is
    /// dropped for good each time. In the end everybody reads what they would have read of all at once.
    #[test]
    fn what_arrives_in_parts_is_read_as_what_was_there_at_once(turned in any::<u64>(), at_once in 1..6_usize) {
        let (mut everybody, mut copy) = Everybody::founded();
        everybody.invites(&mut copy, "Ben", Role::Editor);
        everybody.comes_in(&mut copy, "Ben");
        everybody.decides(&mut copy);
        everybody.invites(&mut copy, "Carol", Role::Viewer);
        let mut desktop = copy.clone();
        everybody.comes_in(&mut copy, "Carol");
        everybody.decides(&mut copy);
        everybody.invites(&mut desktop, "Dave", Role::Editor);
        everybody.comes_in(&mut desktop, "Dave");
        everybody.decides(&mut desktop);
        copy.meets(&mut desktop);
        everybody.decides(&mut copy);
        let cut: Vec<Vec<u8>> = copy.records.iter().filter_map(|bytes| cut_to_one_epoch(bytes)).collect();
        prop_assert!(!cut.is_empty());
        for name in ["Ana", "Ben", "Carol", "Dave"] {
            let own = everybody.own(name);
            let all = copy.read_with(&own);
            let mut coming: Vec<(bool, Vec<u8>)> = copy.lines.iter().map(|line| (true, line.clone())).collect();
            coming.extend(copy.records.iter().chain(&cut).map(|record| (false, record.clone())));
            coming.sort_by_key(|(_, bytes)| sha256(&[&turned.to_be_bytes()[..], bytes].concat()));
            let (mut here, mut dropped) = (Copy::default(), BTreeSet::new());
            for part in coming.chunks(at_once) {
                for (is_line, bytes) in part {
                    if *is_line { here.lines.push(bytes.clone()) } else { here.records.push(bytes.clone()) }
                }
                dropped.extend(here.read_with(&own).to_drop);
                here.records.retain(|bytes| !dropped.contains(&sha256(bytes)));
            }
            let read = here.read_with(&own);
            prop_assert_eq!(&read.records, &all.records, "{}", name);
            prop_assert!(read.keys.epochs().eq(all.keys.epochs()), "{}", name);
            prop_assert!(dropped.iter().all(|hash| !copy.records.iter().any(|bytes| sha256(bytes) == *hash)));
        }
    }
}

/// The sealed record `bytes` as somebody without any key can cut it: only the first of its epochs is left. `None` when it has one.
fn cut_to_one_epoch(bytes: &[u8]) -> Option<Vec<u8>> {
    let count = read_people_record(bytes)?.epochs.len();
    let keys = 35 + 32 * count;
    let sealed = keys + claudia_encrypt::SEALED_KEY * count;
    let one = [
        &bytes[..33],
        &[0, 1],
        &bytes[35..67],
        &bytes[keys..keys + claudia_encrypt::SEALED_KEY],
        &bytes[sealed..],
    ];
    (count > 1).then(|| one.concat())
}

/// Must not break: E18.9. The key risk of giving keys afterwards: the record that says so is sealed for an epoch whose keys are just what
/// somebody lacks. By the records they have them, so nobody ever gives them again.
#[test]
fn must_not_break_who_was_invited_apart_can_read_who_gives_them_keys() {
    let (mut everybody, mut laptop) = Everybody::founded();
    everybody.invites(&mut laptop, "Dave", Role::Editor);
    everybody.comes_in(&mut laptop, "Dave");
    let mut desktop = laptop.clone();
    everybody.invites(&mut laptop, "Ben", Role::Editor);
    everybody.decides(&mut desktop);
    laptop.meets(&mut desktop);
    everybody.settles(&mut laptop, "Ana");
    everybody.comes_in(&mut laptop, "Ben");
    everybody.decides(&mut laptop);
    everybody.check(&laptop);
}

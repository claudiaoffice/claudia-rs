//! Several devices that change the people and begin epochs while they are apart, and then meet.

use super::*;

/// A device, where `user` is signed in.
struct Device {
    user: &'static str,
    /// The numbers of the records it has.
    has: BTreeSet<u8>,
}

/// Everything that was ever made, on whichever device.
struct World {
    records: Records,
    /// Whom the keys of each epoch were sealed for in truth.
    sealed_for: BTreeMap<u8, BTreeSet<PublicKeys>>,
    /// The epochs whose keys each one opens in truth.
    opens: BTreeMap<u8, BTreeSet<PeopleRecordId>>,
    devices: Vec<Device>,
    made: u8,
    codes: u8,
    /// Turns the ids about, so that a later record may have the lower one.
    turn: u8,
}

fn author_of(name: &str) -> AuthorId {
    match name {
        "Ana" => ANA,
        "Ben" => BEN,
        _ => CAROL,
    }
}

impl World {
    /// Ana has two devices, Ben and Carol one each, though they are not invited yet.
    fn new(turn: u8) -> Self {
        let device = |user| Device {
            user,
            has: [1, 2].into(),
        };
        Self {
            records: Records::of_anas_document(),
            sealed_for: BTreeMap::new(),
            opens: BTreeMap::new(),
            devices: ["Ana", "Ana", "Ben", "Carol"].map(device).into(),
            made: 2,
            codes: 0,
            turn,
        }
    }

    /// The records on the device.
    fn here(&self, device: usize) -> Records {
        let has = &self.devices[device].has;
        let records = self.records.0.iter().filter(|(id, _)| has.contains(&id.0[0]));
        Records(records.map(|(id, record)| (*id, record.clone())).collect())
    }

    fn people(&self, device: usize) -> People {
        self.here(device).people()
    }

    /// Whether the slots of the user `name` on the device hold `keys`: their own, or those of a code they used.
    fn has_keys(&self, device: usize, name: &str, theirs: &PublicKeys) -> bool {
        let used = self.devices[device].has.iter().any(|&number| {
            let record = &self.records.0[&id(number)];
            matches!(record.change, PeopleChange::Accepted { user, .. } if user == author_of(name))
                && record.signer == theirs.signing
        });
        *theirs == keys(name) || used
    }

    /// The epochs whose keys the user `name` can have by what is on the device.
    fn held(&self, device: usize, name: &str) -> BTreeSet<PeopleRecordId> {
        let here = &self.devices[device].has;
        let sealed = self.sealed_for.iter().filter(|(epoch, _)| here.contains(epoch));
        let mut next: Vec<u8> = sealed
            .filter(|(_, holders)| holders.iter().any(|theirs| self.has_keys(device, name, theirs)))
            .map(|(&epoch, _)| epoch)
            .collect();
        let mut held = BTreeSet::new();
        while let Some(epoch) = next.pop() {
            if held.insert(id(epoch)) {
                next.extend(self.opens[&epoch].iter().map(|older| older.0[0]));
            }
        }
        held
    }

    /// Adds a record made on the device, under an id nobody foresees; none once there is no number left.
    fn make(
        &mut self,
        device: usize,
        signer: &str,
        knew: BTreeSet<PeopleRecordId>,
        change: PeopleChange,
    ) -> Option<u8> {
        if self.made >= 97 {
            return None;
        }
        self.made += 1;
        // 3 to 97, in an order of its own: 95 and the factor have no divisor in common.
        let number = 3 + u8::try_from((u16::from(self.made - 3) * 37 + u16::from(self.turn)) % 95).unwrap();
        let signer = keys(signer).signing;
        self.records.0.insert(id(number), PeopleRecord { signer, knew, change });
        self.devices[device].has.insert(number);
        Some(number)
    }

    /// One of Ana's devices invites `name`, in place of whoever came in under it before if `anew`.
    fn invite(&mut self, device: usize, name: &str, role: Role, anew: bool) {
        let people = self.people(device);
        let compared = name.to_lowercase();
        let had = |record: &PeopleRecord| matches!(&record.change, PeopleChange::Invited { compared_name, .. } if *compared_name == compared);
        let has = &self.devices[device].has;
        let before: Vec<u8> = has
            .iter()
            .copied()
            .filter(|&number| had(&self.records.0[&id(number)]))
            .collect();
        if (!anew && !before.is_empty()) || self.codes == 50 {
            return;
        }
        self.codes += 1;
        let code = format!("code {}", self.codes);
        self.make(
            device,
            "Ana",
            people.owners_heads().clone(),
            invited(name, role, &code, &before),
        );
    }

    /// The user of the device comes in with a code that is open there.
    fn come_in(&mut self, device: usize) {
        let user = self.devices[device].user;
        let people = self.people(device);
        for number in self.devices[device].has.clone() {
            let record = &self.records.0[&id(number)];
            let PeopleChange::Invited { name, locator, .. } = &record.change else {
                continue;
            };
            if name == user && people.code(locator) == Some(CodeState::Open(id(number))) {
                let code = format!("code {}", locator[0] - 100);
                self.make(device, &code, ids(&[number]), accepted(number, author_of(user), user));
                return;
            }
        }
    }

    /// One of Ana's devices says who came in.
    fn decide(&mut self, device: usize) {
        for decide in self.people(device).to_decide().to_vec() {
            let change = match decide {
                ToDecide::Confirm {
                    invitation, acceptance, ..
                } => confirmed(invitation.0[0], acceptance.0[0]),
                ToDecide::Void(invitations) => PeopleChange::Voided { invitations },
            };
            let knew = self.people(device).owners_heads().clone();
            self.make(device, "Ana", knew, change);
        }
    }

    /// The user of the device writes: does what the list of people says, until there is an epoch to write with. Gives that.
    fn write(&mut self, device: usize) -> Option<PeopleRecordId> {
        let user = self.devices[device].user;
        for _ in 0..2 {
            let people = self.people(device);
            let held = self.held(device, user);
            let epochs = self.here(device).epochs();
            let today = epochs.key_holders().clone();
            let does = epochs.for_writing(author_of(user), &held)?;
            if let EpochForWriting::Use(epoch) = does {
                self.only_todays_have(device, epoch, &today);
                return Some(epoch);
            }
            self.seal(device, does, &people, today)?;
        }
        panic!("one record is always enough");
    }

    /// The user of the device shares or begins the epoch that `does` says, for those who count `today`. `None` once there is no number
    /// left for a record.
    fn seal(&mut self, device: usize, does: EpochForWriting, people: &People, today: KeyHolders) -> Option<()> {
        let user = self.devices[device].user;
        let knew = people.owners_heads().clone();
        let (epoch, opens) = match does {
            EpochForWriting::Use(_) => return Some(()),
            EpochForWriting::Share { epoch, .. } => {
                self.make(device, user, knew, shared(epoch.0[0]))?;
                (epoch.0[0], None)
            }
            EpochForWriting::Begin(follows) => {
                let numbers: Vec<u8> = follows.iter().map(|id| id.0[0]).collect();
                (self.make(device, user, knew, begun(&numbers))?, Some(follows))
            }
        };
        self.sealed_for.entry(epoch).or_default().extend(today.into_keys());
        if let Some(follows) = opens {
            self.opens.insert(epoch, follows);
        }
        Some(())
    }

    /// The user of the device gives keys to those who lack them, until everybody can read all it can.
    fn gives(&mut self, device: usize) {
        let user = self.devices[device].user;
        for _ in 0..20 {
            let held = self.held(device, user);
            let epochs = self.here(device).epochs();
            let Some(does) = epochs.to_give(author_of(user), &held) else {
                return;
            };
            let today = epochs.key_holders().clone();
            if self.seal(device, does, &self.people(device), today).is_none() {
                return;
            }
        }
        panic!("it comes to an end");
    }

    /// Checks that by what is on the device, nobody opens `epoch` who isn't to.
    fn only_todays_have(&self, device: usize, epoch: PeopleRecordId, today: &KeyHolders) {
        let here = &self.devices[device].has;
        for (from, holders) in self.sealed_for.iter().filter(|(from, _)| here.contains(from)) {
            let mut next = vec![id(*from)];
            while let Some(at) = next.pop() {
                next.extend(&self.opens[&at.0[0]]);
                // A sharing that didn't come here can have given the keys to others: nobody can know that.
                let shared_elsewhere = self
                    .records
                    .0
                    .iter()
                    .any(|(record, made)| made.change == shared(*from) && !here.contains(&record.0[0]));
                if at == epoch && !shared_elsewhere {
                    assert!(
                        holders.iter().all(|holder| today.contains_key(holder)),
                        "{from} opens {epoch:?}"
                    );
                }
            }
        }
    }

    fn sync(&mut self, one: usize, other: usize) {
        let both: BTreeSet<u8> = self.devices[one].has.union(&self.devices[other].has).copied().collect();
        self.devices[one].has.clone_from(&both);
        self.devices[other].has = both;
    }

    fn all_meet(&mut self) {
        for _ in 0..2 {
            for device in 1..self.devices.len() {
                self.sync(0, device);
            }
        }
    }
}

/// What happens on one of the devices.
#[derive(Debug, Clone)]
enum Happens {
    Invites {
        by: usize,
        ben: bool,
        looks: bool,
        anew: bool,
    },
    ComesIn(usize),
    Decides(usize),
    Writes(usize),
    Meets(usize, usize),
}

fn happens() -> impl Strategy<Value = Happens> {
    prop_oneof![
        2 => (0..2_usize, any::<bool>(), any::<bool>(), any::<bool>())
            .prop_map(|(by, ben, looks, anew)| Happens::Invites { by, ben, looks, anew }),
        3 => (2..4_usize).prop_map(Happens::ComesIn),
        2 => (0..2_usize).prop_map(Happens::Decides),
        4 => (0..4_usize).prop_map(Happens::Writes),
        5 => (0..4_usize, 0..4_usize).prop_map(|(one, other)| Happens::Meets(one, other)),
    ]
}

proptest! {
    // Each case is many devices' work, so a quarter of the usual number.
    #![proptest_config(ProptestConfig::with_cases(ProptestConfig::default().cases / 4))]

    /// Whatever happened apart, nobody writes with an epoch that somebody opens who isn't to; and once all have met, they soon
    /// write with one epoch, and everybody who counts has its keys.
    #[test]
    fn devices_that_were_apart_settle_on_one_epoch(turn in 0..95_u8, happened in proptest::collection::vec(happens(), 0..40)) {
        let mut world = World::new(turn);
        for one in happened {
            match one {
                Happens::Invites { by, ben, looks, anew } => {
                    let role = if looks { Role::Viewer } else { Role::Editor };
                    world.invite(by, if ben { "Ben" } else { "Carol" }, role, anew);
                }
                Happens::ComesIn(device) => world.come_in(device),
                Happens::Decides(device) => world.decide(device),
                Happens::Writes(device) => { world.write(device); }
                Happens::Meets(one, other) => world.sync(one, other),
            }
        }
        prop_assume!(world.made < 85);
        world.all_meet();
        world.decide(0);
        world.all_meet();
        let writes = |world: &mut World| -> Vec<Option<PeopleRecordId>> {
            (0..4).map(|device| world.write(device)).collect()
        };
        // Each may have begun one, or shared one, before they heard of the others'.
        writes(&mut world);
        world.all_meet();
        writes(&mut world);
        world.all_meet();
        let made = world.made;
        let used = writes(&mut world);
        prop_assert_eq!(made, world.made, "nothing more is needed");
        let epoch = used[0].unwrap();
        let people = world.people(0);
        for (device, used) in used.iter().enumerate() {
            let user = world.devices[device].user;
            let counts = people.user(author_of(user)).filter(|user| user.confirmed);
            if let Some(counts) = counts {
                prop_assert!(world.held(device, user).contains(&epoch), "{} has its keys", user);
                let expected = (counts.role != Role::Viewer).then_some(epoch);
                prop_assert_eq!(*used, expected, "{}", user);
            }
        }

        // What was begun apart and lacks somebody is given to them unasked. Then everybody can read everything.
        for device in 0..4 {
            world.gives(device);
            world.all_meet();
        }
        for device in 1..4 {
            let user = world.devices[device].user;
            if people.user(author_of(user)).is_some_and(|user| user.confirmed) {
                prop_assert_eq!(world.held(device, user), world.held(0, "Ana"), "{} reads everything", user);
            }
        }
        let made = world.made;
        let used: BTreeSet<_> = writes(&mut world).into_iter().flatten().collect();
        for device in 0..4 {
            world.gives(device);
        }
        prop_assert_eq!((used.len(), world.made), (1, made), "still one for all, though it may be another");
        let epoch = *used.first().unwrap();

        let sealed_for: BTreeSet<_> = world.here(0).epochs().key_holders().keys().cloned().collect();
        prop_assert_eq!(&world.sealed_for[&epoch.0[0]], &sealed_for);
    }
}

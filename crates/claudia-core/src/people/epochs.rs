//! The epochs of a document (D3193, D3264): which there are, whose keys open them, and which one a device writes with.
//!
//! Whom the keys of an epoch were sealed for can't be seen, so it follows from the records: those who count by what the record
//! that began it builds on. Whoever has the keys of an epoch also has those of every epoch it follows.

use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};

use super::came_in::CameIn;
use super::list::Known;
use super::{People, PeopleChange, PeopleRecord, PublicKey, PublicKeys, Role};
use crate::replication::AuthorId;
use crate::storage::PeopleRecordId;

/// Which of an epoch's keys somebody has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EpochAccess {
    /// Those of the people and the view, for who may only look.
    PeopleAndView,
    /// All four, for owners and editors.
    Everything,
}

impl From<Role> for EpochAccess {
    fn from(role: Role) -> Self {
        match role {
            Role::Owner | Role::Editor => Self::Everything,
            Role::Viewer => Self::PeopleAndView,
        }
    }
}

/// Whoever has keys of an epoch: users by their own keys, open invitations by those made for them.
pub type KeyHolders = BTreeMap<PublicKeys, EpochAccess>;

/// Adds `more` to `holders`, each with the wider access of the two.
fn add(holders: &mut KeyHolders, more: &KeyHolders) {
    for (keys, &access) in more {
        let had = holders.entry(keys.clone()).or_insert(access);
        *had = access.max(*had);
    }
}

/// Those of `holders` who have not as much in `there`.
fn lacking(holders: &KeyHolders, there: &KeyHolders) -> KeyHolders {
    let lacks = holders
        .iter()
        .filter(|(keys, access)| there.get(*keys).is_none_or(|had| had < *access));
    lacks.map(|(keys, &access)| (keys.clone(), access)).collect()
}

/// One epoch, as the record that began it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Epoch {
    /// The epochs whose keys its own open. Not all of them need be known here.
    pub follows: BTreeSet<PeopleRecordId>,
    /// The hashes of its keys, for the parts people, view, steps and chat.
    pub key_hashes: [[u8; 32]; 4],
    /// Whom its keys were sealed for.
    pub holders: KeyHolders,
    /// Who can have its keys: its holders, and those of every epoch that follows it, directly or not.
    readers: KeyHolders,
    /// Whether somebody else can have them too, who was confirmed but whose own record is not here.
    unknown_reader: bool,
}

/// What a device does that wants to write, or gives keys to those who lack them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EpochForWriting {
    /// It writes with this epoch.
    Use(PeopleRecordId),
    /// It seals the keys of this epoch for those who lack them, and says so in a record.
    Share {
        /// The epoch.
        epoch: PeopleRecordId,
        /// Who lacks its keys, and which they get.
        with: KeyHolders,
    },
    /// It begins an epoch for everybody in [`Epochs::key_holders`], which follows these.
    Begin(BTreeSet<PeopleRecordId>),
}

/// The epochs that some epochs follow.
type Links = BTreeMap<PeopleRecordId, BTreeSet<PeopleRecordId>>;

/// The epochs of a document, and who is to have the keys of one now. Apart from [`People`], as working them out takes longer:
/// a device does it when it has to choose one, once for each change of the people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Epochs {
    begun: BTreeMap<PeopleRecordId, Epoch>,
    /// Which epochs each follows, as far as that counts here.
    links: Links,
    /// Each epoch after all those that follow it.
    followers_first: Vec<PeopleRecordId>,
    now: Counting,
    /// Everybody who may write, and whether they are confirmed.
    writers: BTreeMap<AuthorId, bool>,
}

/// Who counts by some of the records.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Counting {
    holders: KeyHolders,
    /// What those sign with who may begin or share an epoch.
    may_begin: BTreeSet<PublicKey>,
    /// Whether somebody was confirmed whose keys are not known here.
    lacks_somebody: bool,
    /// The invitation whose keys somebody has beside their own.
    came_in_by: BTreeMap<PublicKeys, PublicKeys>,
}

impl Counting {
    /// By `records`, in a document whose first owner has `owner`.
    fn by(records: &BTreeMap<PeopleRecordId, &PeopleRecord>, owner: &PublicKeys) -> Self {
        let came_in = CameIn::of(records, &owner.signing).outcome();
        let mut holders = KeyHolders::from([(owner.clone(), EpochAccess::Everything)]);
        let mut may_begin = BTreeSet::from([owner.signing.clone()]);
        for user in came_in.users.values().filter(|user| user.confirmed) {
            add(&mut holders, &[(user.keys.clone(), user.role.into())].into());
            if user.role != Role::Viewer {
                may_begin.insert(user.keys.signing.clone());
            }
        }
        for (keys, role) in came_in.open_invitations {
            add(&mut holders, &[(keys, role.into())].into());
        }
        Self {
            holders,
            may_begin,
            lacks_somebody: !came_in.lacking_acceptances.is_empty(),
            came_in_by: came_in.came_in_by,
        }
    }
}

/// What some of the owner's records build on, and who counts by them.
struct Past {
    owners: BTreeSet<PeopleRecordId>,
    counting: Counting,
}

/// The pasts of the records about epochs. Many of these build on the same, so each is worked out once.
struct Pasts<'a> {
    /// The records that say who counts: the owner's, and those of who came in.
    records: BTreeMap<PeopleRecordId, &'a PeopleRecord>,
    /// What everybody signs with who ever was a user.
    signers: BTreeSet<&'a PublicKey>,
    owner: &'a PublicKeys,
    known: BTreeMap<&'a BTreeSet<PeopleRecordId>, Option<Past>>,
}

impl<'a> Pasts<'a> {
    /// The past of `record`, if its signer might begin or share an epoch by it.
    fn of(&mut self, record: &'a PeopleRecord) -> Option<&Past> {
        if !self.signers.contains(&record.signer) {
            return None;
        }
        let past = match self.known.entry(&record.knew) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(new) => new.insert(past(&self.records, self.owner, &record.knew)),
        };
        let past = past.as_ref()?;
        past.counting.may_begin.contains(&record.signer).then_some(past)
    }
}

/// What building on `knew` is; `None` when that is not what an honest device names: records of the owner of which none builds
/// on another. So nobody makes this work much by naming always others.
fn past(
    records: &BTreeMap<PeopleRecordId, &PeopleRecord>,
    owner: &PublicKeys,
    knew: &BTreeSet<PeopleRecordId>,
) -> Option<Past> {
    let is_owners = |record: &PeopleRecord| record.signer == owner.signing;
    if !knew
        .iter()
        .all(|id| records.get(id).is_some_and(|record| is_owners(record)))
    {
        return None;
    }
    let mut owners = BTreeSet::new();
    let mut next: Vec<_> = knew.iter().copied().collect();
    while let Some(id) = next.pop() {
        let Some(record) = records.get(&id) else { continue };
        for &before in &record.knew {
            if knew.contains(&before) {
                return None;
            }
            if owners.insert(before) {
                next.push(before);
            }
        }
    }
    owners.extend(knew);
    let then = records
        .iter()
        .filter(|(id, record)| owners.contains(id) || !is_owners(record));
    let counting = Counting::by(&then.map(|(&id, &record)| (id, record)).collect(), owner);
    Some(Past { owners, counting })
}

impl Epochs {
    /// Those of the document of `people`, by the `records` they were worked out from; `None` when these are others.
    #[must_use]
    pub fn of(people: &People, records: &BTreeMap<PeopleRecordId, PeopleRecord>) -> Option<Self> {
        Self::without_links(people, records, &BTreeMap::new())
    }

    /// As [`of`](Self::of), where `unopened` are the epochs whose keys, as this device tried, don't open those of the epochs beside them that
    /// they say to follow: a changed claudia began them. They follow these no more, so whoever counts gets the keys of both.
    #[must_use]
    pub fn without_links(
        people: &People,
        records: &BTreeMap<PeopleRecordId, PeopleRecord>,
        unopened: &BTreeMap<PeopleRecordId, BTreeSet<PeopleRecordId>>,
    ) -> Option<Self> {
        let first = people.first_record();
        let records = &Known::from(first, records.get(&first)?, records).records;
        let owner = &people.user(people.founder())?.keys;
        let writers = people.users().filter(|(_, user)| user.role != Role::Viewer);
        let says_who_counts = |record: &PeopleRecord| {
            record.signer == owner.signing || matches!(record.change, PeopleChange::Accepted { .. })
        };
        let mut pasts = Pasts {
            records: records
                .iter()
                .filter(|(_, record)| says_who_counts(record))
                .map(|(&id, &record)| (id, record))
                .collect(),
            signers: people.ever_signed_with(),
            owner,
            known: BTreeMap::new(),
        };
        let mut epochs = BTreeMap::new();
        let mut links = Links::new();
        for (&id, record) in records {
            let PeopleChange::EpochBegun {
                follows, key_hashes, ..
            } = &record.change
            else {
                continue;
            };
            let Some(past) = pasts.of(record) else { continue };
            let holders = past.counting.holders.clone();
            // Only what was begun by records known then can be followed. So somebody who is out by now and goes on building on
            // what was before has no hand in the epochs begun since.
            let known_then = |followed: &&PeopleRecordId| {
                let followed = records.get(*followed);
                followed.is_some_and(|followed| followed.knew.is_subset(&past.owners))
            };
            let opens = |followed: &&PeopleRecordId| !unopened.get(&id).is_some_and(|not| not.contains(*followed));
            links.insert(id, follows.iter().filter(known_then).filter(opens).copied().collect());
            let epoch = Epoch {
                follows: follows.clone(),
                key_hashes: *key_hashes,
                readers: holders.clone(),
                holders,
                unknown_reader: past.counting.lacks_somebody,
            };
            epochs.insert(id, epoch);
        }
        for record in records.values() {
            if let PeopleChange::Invited { role, keys, opens, .. } = &record.change
                && let Some(past) = pasts.of(record)
            {
                let holder = KeyHolders::from([(keys.clone(), (*role).into())]);
                for opened in opens.keys() {
                    if let (Some(opened), Some(begun)) = (epochs.get_mut(opened), records.get(opened))
                        && begun.knew.is_subset(&past.owners)
                    {
                        add(&mut opened.holders, &holder);
                        add(&mut opened.readers, &holder);
                    }
                }
            }
            if let PeopleChange::EpochShared { epoch, .. } = &record.change
                && let (Some(shared), Some(begun)) = (epochs.get_mut(epoch), records.get(epoch))
                && let Some(past) = pasts.of(record)
                && begun.knew.is_subset(&past.owners)
            {
                add(&mut shared.holders, &past.counting.holders);
                add(&mut shared.readers, &past.counting.holders);
                shared.unknown_reader |= past.counting.lacks_somebody;
            }
        }
        let followers_first = followers_first(&epochs, &links);
        for id in &followers_first {
            let Some(epoch) = epochs.get(id) else { continue };
            let (readers, unknown_reader) = (epoch.readers.clone(), epoch.unknown_reader);
            for followed in links.get(id).into_iter().flatten() {
                if let Some(followed) = epochs.get_mut(followed) {
                    add(&mut followed.readers, &readers);
                    followed.unknown_reader |= unknown_reader;
                }
            }
        }
        Some(Self {
            begun: epochs,
            links,
            followers_first,
            now: Counting::by(records, owner),
            writers: writers.map(|(author, user)| (author, user.confirmed)).collect(),
        })
    }

    /// Those of `among` that no other of them follows, directly or not.
    fn newest(&self, among: &BTreeSet<PeopleRecordId>) -> BTreeSet<PeopleRecordId> {
        let mut followed = BTreeSet::new();
        for id in &self.followers_first {
            if (among.contains(id) || followed.contains(id))
                && let Some(follows) = self.links.get(id)
            {
                followed.extend(follows);
            }
        }
        among.difference(&followed).copied().collect()
    }

    /// What the device of `writer`, which has the keys of the epochs `held`, does to write. `None` when they can't write for now: they
    /// may not, or nobody confirmed them yet and somebody who is out can have the keys of every epoch here, or a record is
    /// still missing here that says somebody's keys.
    ///
    /// Only an epoch whose keys fit [`Epoch::key_hashes`] is to be among `held`, and only once the device tried whether they open those
    /// of the epochs it follows ([`without_links`](Self::without_links)): a changed claudia can begin one that holds something else.
    #[must_use]
    pub fn for_writing(&self, writer: AuthorId, held: &BTreeSet<PeopleRecordId>) -> Option<EpochForWriting> {
        let may_begin = *self.writers.get(&writer)?;
        // Without the keys of any epoch there is, one begun now would follow none, and who gets its keys could not read what was before.
        if self.now.lacks_somebody || (held.is_empty() && !self.begun.is_empty()) {
            return None;
        }
        let usable = held.iter().copied().filter(|&id| {
            let epoch = self.get(id);
            epoch.is_some_and(|epoch| self.is_safe(epoch) && epoch.holders == self.now.holders)
        });
        if let Some(&epoch) = self.newest(&usable.collect()).first() {
            return Some(EpochForWriting::Use(epoch));
        }
        let newest = self.to_follow(held);
        let mut safe = newest
            .iter()
            .copied()
            .filter(|&id| self.get(id).is_some_and(|epoch| self.is_safe(epoch)));
        if !may_begin {
            // It only lacks somebody, who gets its keys from whoever may give them (D3264).
            return safe.next().map(EpochForWriting::Use);
        }
        // Of several that no other follows, those who are new would get one, and could not read what the others sealed.
        if let (Some(epoch), 1) = (safe.next(), newest.len()) {
            let with = self.lacking(epoch);
            return Some(EpochForWriting::Share { epoch, with });
        }
        Some(EpochForWriting::Begin(newest))
    }

    /// What the device of `writer`, which has the keys of the epochs `held`, does so that everybody who counts today can read what was
    /// written with each of them, also when it has an epoch to write with; `None` when they all can, or the user is nobody who gives
    /// keys. After it, it is to be asked again.
    ///
    /// Otherwise nobody would do it: whoever lacks the keys can't say so, and an epoch begun apart comes to light only once another is in
    /// use.
    #[must_use]
    pub fn to_give(&self, writer: AuthorId, held: &BTreeSet<PeopleRecordId>) -> Option<EpochForWriting> {
        if !*self.writers.get(&writer)? || self.now.lacks_somebody {
            return None;
        }
        let unread = held.iter().copied().filter(|&id| {
            let epoch = self.get(id);
            epoch.is_some_and(|epoch| !lacking(&self.now.holders, &epoch.readers).is_empty())
        });
        let newest = self.newest(&unread.collect());
        let &epoch = newest.first()?;
        Some(match self.get(epoch).filter(|epoch| self.is_safe(epoch)) {
            Some(of) => EpochForWriting::Share {
                epoch,
                with: lacking(&self.now.holders, &of.readers),
            },
            // Its keys would open to who is new what somebody who is out can read too; a new one that follows it does not.
            None => EpochForWriting::Begin(self.to_follow(held)),
        })
    }

    /// Whether nobody can have the keys of `epoch` who is not to have them now.
    fn is_safe(&self, epoch: &Epoch) -> bool {
        !epoch.unknown_reader && lacking(&epoch.readers, &self.now.holders).is_empty()
    }

    /// The newest of the epochs `held` whose keys nobody can have who is out: for what is said now and kept nowhere, also by who may only look.
    #[must_use]
    pub fn newest_safe(&self, held: &BTreeSet<PeopleRecordId>) -> Option<PeopleRecordId> {
        let is_safe = |id: &PeopleRecordId| self.get(*id).is_some_and(|epoch| self.is_safe(epoch));
        self.newest(&held.iter().copied().filter(is_safe).collect())
            .first()
            .copied()
    }

    /// Those of the epochs `held` that a new one follows: all that no other of them follows.
    #[must_use]
    pub fn to_follow(&self, held: &BTreeSet<PeopleRecordId>) -> BTreeSet<PeopleRecordId> {
        let known = held.iter().filter(|id| self.begun.contains_key(id));
        self.newest(&known.copied().collect())
    }

    /// The epochs that the record is sealed for by which a device with the keys of the epochs `held` `does` what gives somebody keys: those
    /// every record is sealed for, and one that each who gets keys can read already. Otherwise it could be just the one whose keys they lack:
    /// they could not read who gives them these, and by the records they would have them.
    #[must_use]
    pub fn sealed_for(&self, does: &EpochForWriting, held: &BTreeSet<PeopleRecordId>) -> BTreeSet<PeopleRecordId> {
        let (mut epochs, with) = match does {
            EpochForWriting::Use(_) => (self.to_follow(held), None),
            EpochForWriting::Share { with, .. } => (self.to_follow(held), Some(with)),
            EpochForWriting::Begin(follows) => (follows.clone(), Some(&self.now.holders)),
        };
        for keys in with.into_iter().flat_map(KeyHolders::keys) {
            let came_in_by = self.now.came_in_by.get(keys);
            let reads = |id: &PeopleRecordId| {
                let readers = self.get(*id).map(|epoch| &epoch.readers);
                readers.is_some_and(|readers| {
                    readers.contains_key(keys) || came_in_by.is_some_and(|invitation| readers.contains_key(invitation))
                })
            };
            if !epochs.iter().any(reads) {
                // The newest, as more will have it.
                let read = held.iter().copied().filter(|id| reads(id)).collect();
                epochs.extend(self.newest(&read).first());
            }
        }
        epochs
    }

    /// Who counts now and lacks keys of the epoch `id`, and which they are to get. Giving them
    /// is always said by [`PeopleChange::EpochShared`], as otherwise nobody would know that they have them.
    #[must_use]
    pub fn lacking(&self, id: PeopleRecordId) -> KeyHolders {
        let epoch = self.begun.get(&id);
        epoch.map_or_default(|epoch| lacking(&self.now.holders, &epoch.holders))
    }

    /// Who is to have the keys of an epoch begun now.
    #[must_use]
    pub fn key_holders(&self) -> &KeyHolders {
        &self.now.holders
    }

    /// The epoch `id`; `None` when no record that counts began one of that name.
    #[must_use]
    pub fn get(&self, id: PeopleRecordId) -> Option<&Epoch> {
        self.begun.get(&id)
    }

    /// Every epoch, by its id.
    pub fn iter(&self) -> impl Iterator<Item = (PeopleRecordId, &Epoch)> {
        self.begun.iter().map(|(&id, epoch)| (id, epoch))
    }
}

/// The ids of `epochs`, each after all those that follow it by `links`.
fn followers_first(epochs: &BTreeMap<PeopleRecordId, Epoch>, links: &Links) -> Vec<PeopleRecordId> {
    let mut followers: BTreeMap<PeopleRecordId, usize> = epochs.keys().map(|&id| (id, 0)).collect();
    for followed in links.values().flatten() {
        if let Some(number) = followers.get_mut(followed) {
            *number += 1;
        }
    }
    let unfollowed = followers.iter().filter(|(_, number)| **number == 0);
    let mut next: Vec<_> = unfollowed.map(|(&id, _)| id).collect();
    let mut ordered = Vec::with_capacity(epochs.len());
    while let Some(id) = next.pop() {
        ordered.push(id);
        for followed in links.get(&id).into_iter().flatten() {
            if let Some(number) = followers.get_mut(followed) {
                *number -= 1;
                if *number == 0 {
                    next.push(*followed);
                }
            }
        }
    }
    ordered
}

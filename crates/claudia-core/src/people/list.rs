//! The list of a document's users, worked out from its people records.

use std::collections::{BTreeMap, BTreeSet};

use super::came_in::{CameIn, Outcome};
use super::{CodeState, InvitedPerson, PeopleChange, PeopleRecord, PublicKey, PublicKeys, Role, ToDecide, WhyOut};
use crate::replication::{AuthorId, Dot, OpeningId};
use crate::storage::{KeySlotHash, PeopleRecordId, SpentCode};

/// The people of a document as its records make them: the same on every device that has the same records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct People {
    first: PeopleRecordId,
    document: Dot,
    /// The first owner, who made the document; others may own it too one day (E2.13).
    founder: AuthorId,
    users: BTreeMap<AuthorId, User>,
    came_in: Outcome,
    owners_heads: BTreeSet<PeopleRecordId>,
}

/// One user of the document.
#[derive(Clone, PartialEq, Eq)]
pub struct User {
    /// What they are called, for good.
    pub name: String,
    /// What they may do.
    pub role: Role,
    /// Their keys.
    pub keys: PublicKeys,
    /// Their key slot, once a record names it.
    pub key_slot: Option<KeySlotHash>,
    /// Whether an owner's device confirmed them (D3195): until then only their own device lets them write.
    pub confirmed: bool,
    /// How far their claims and releases don't count, for each opening of theirs: those from before they were confirmed.
    pub locks_until: BTreeMap<OpeningId, u64>,
}

impl std::fmt::Debug for User {
    /// Leaves the name out, so that it reaches no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("User")
            .field("role", &self.role)
            .field("confirmed", &self.confirmed)
            .finish_non_exhaustive()
    }
}

impl People {
    /// The people that `records` make, each under its id, of the document whose first record is `first`; `None` when that
    /// one is not here, or makes no owner. Which record is the first is for the caller to know, as anybody could add another:
    /// the key slot somebody opened names it (D3194).
    ///
    /// A record that builds on one not here waits, and changes nothing yet.
    #[must_use]
    pub fn of(first: PeopleRecordId, records: &BTreeMap<PeopleRecordId, PeopleRecord>) -> Option<Self> {
        let founding = records.get(&first)?;
        let PeopleChange::Founded {
            document,
            user,
            name,
            keys,
        } = &founding.change
        else {
            return None;
        };
        if founding.signer != keys.signing || !founding.knew.is_empty() {
            return None;
        }
        let known = Known::from(first, founding, records);
        let founder = User {
            name: name.clone(),
            role: Role::Owner,
            keys: keys.clone(),
            key_slot: known.founders_slot(&keys.signing),
            confirmed: true,
            locks_until: BTreeMap::new(),
        };
        let mut came_in = CameIn::of(&known.records, &keys.signing).outcome();
        let mut users = std::mem::take(&mut came_in.users);
        // Last, so that nobody comes in under the owner's id.
        users.insert(*user, founder);
        came_in.out.remove(user);
        Some(Self {
            first,
            document: *document,
            founder: *user,
            users,
            came_in,
            owners_heads: known.heads_by(&keys.signing),
        })
    }

    /// The document's first people record.
    #[must_use]
    pub fn first_record(&self) -> PeopleRecordId {
        self.first
    }

    /// The document these are the people of, by its creating step.
    #[must_use]
    pub fn document(&self) -> Dot {
        self.document
    }

    /// The author id of the user who made the document.
    #[must_use]
    pub fn founder(&self) -> AuthorId {
        self.founder
    }

    /// The user whose author id is `user`; `None` when there is none.
    #[must_use]
    pub fn user(&self, user: AuthorId) -> Option<&User> {
        self.users.get(&user)
    }

    /// Whether a record signed with `key` is to be kept however many there are: a user's, or one of the first
    /// 8 of somebody who has a code.
    #[must_use]
    pub fn keeps_what_is_signed_with(&self, key: &PublicKey) -> bool {
        let came_in = self.came_in.codes_sign_with.get(key);
        self.users.values().any(|user| user.keys.signing == *key)
            || came_in.is_some_and(|&accepted| accepted < ACCEPTANCES_KEPT)
    }

    /// The records of confirmed users that are not here, by which they came in: each is kept however many there are, or nobody could write (D3264).
    #[must_use]
    pub fn lacking_acceptances(&self) -> &BTreeSet<PeopleRecordId> {
        &self.came_in.lacking_acceptances
    }

    /// Whether `slot` lets somebody in: a user's, or that of an invitation that stands.
    #[must_use]
    pub fn names_slot(&self, slot: KeySlotHash) -> bool {
        self.came_in.open_slots.contains(&slot) || self.users.values().any(|user| user.key_slot == Some(slot))
    }

    /// How many key slots the records ever named, and how many of them are still of use.
    #[must_use]
    pub fn slots_named(&self) -> (usize, usize) {
        let own = self.users.values().filter(|user| user.key_slot.is_some()).count();
        let of_use = own + self.came_in.out.len() + self.came_in.open_slots.len();
        (of_use + self.came_in.spent_slots.len(), of_use)
    }

    /// The slots of invitations that let nobody in any more, to be dropped for good (D3203), with what became of their codes. Only ever an invitation's, which an
    /// owner's own record names: so nobody can have the slot of somebody else dropped.
    #[must_use]
    pub fn spent_slots(&self) -> &BTreeMap<KeySlotHash, SpentCode> {
        &self.came_in.spent_slots
    }

    /// Every user, the first owner before the others, who stand in the order of their names.
    pub fn users(&self) -> impl Iterator<Item = (AuthorId, &User)> {
        let founder = self.users.get_key_value(&self.founder);
        let mut others: Vec<_> = self.users.iter().filter(|(id, _)| **id != self.founder).collect();
        others.sort_by(|(one, user), (other, another)| (&user.name, one).cmp(&(&another.name, other)));
        founder.into_iter().chain(others).map(|(&id, user)| (id, user))
    }

    /// What everybody signs with who ever was a user, also when they are out.
    pub(super) fn ever_signed_with(&self) -> BTreeSet<&PublicKey> {
        let out = self.came_in.out.values().map(|(user, _)| user);
        self.users.values().chain(out).map(|user| &user.keys.signing).collect()
    }

    /// Who came in as `user` with a one-time code and is out, and why.
    #[must_use]
    pub fn out(&self, user: AuthorId) -> Option<(&User, WhyOut)> {
        self.came_in.out.get(&user).map(|(user, why)| (user, *why))
    }

    /// Whether somebody else used the code of the user `name` after them, and was not let in.
    #[must_use]
    pub fn code_tried_again(&self, name: &str) -> bool {
        let mut out = self.came_in.out.values();
        out.any(|(user, why)| *why == WhyOut::TakenByAnother && user.name == name)
    }

    /// Everybody invited who is no confirmed user, in the order of their names as names are compared.
    #[must_use]
    pub fn invited(&self) -> &[InvitedPerson] {
        &self.came_in.invited
    }

    /// Whom a new code for the person called `compared_name`, as names are compared, is for, and the invitations it takes the
    /// place of; `None` when nobody is invited under that name, or they are a confirmed user.
    #[must_use]
    pub fn replaceable(&self, compared_name: &str) -> Option<(&InvitedPerson, &BTreeSet<PeopleRecordId>)> {
        let (person, invitations) = self.came_in.replaceable.get(compared_name)?;
        Some((person, invitations))
    }

    /// What became of the code whose slot has `locator`; `None` when no invitation has such a one.
    #[must_use]
    pub fn code(&self, locator: &[u8; 32]) -> Option<CodeState> {
        let of = self.came_in.codes.iter().find(|(known, _)| known == locator);
        of.map(|(_, state)| *state)
    }

    /// What an owner's device has to say about who came in with a code.
    #[must_use]
    pub fn to_decide(&self) -> &[ToDecide] {
        &self.came_in.to_decide
    }

    /// The owner's records that no other of the owner's names: what the owner's next one builds on. No record of anybody else
    /// is among them, so that nobody's junk makes the owner's wait on a device that passed it over.
    #[must_use]
    pub fn owners_heads(&self) -> &BTreeSet<PeopleRecordId> {
        &self.owners_heads
    }
}

/// How many records of people who used one code are kept beyond the limit of records: more than two of them say nothing new.
const ACCEPTANCES_KEPT: usize = 8;

/// The records that build on the document's first one with nothing missing in between.
pub(super) struct Known<'a> {
    pub(super) records: BTreeMap<PeopleRecordId, &'a PeopleRecord>,
}

impl<'a> Known<'a> {
    pub(super) fn from(
        first: PeopleRecordId,
        founding: &'a PeopleRecord,
        records: &'a BTreeMap<PeopleRecordId, PeopleRecord>,
    ) -> Self {
        let mut known = BTreeMap::from([(first, founding)]);
        // Each record is looked at once for each it builds on, so that a long chain of them holds nothing up.
        let mut builds_on: BTreeMap<PeopleRecordId, Vec<PeopleRecordId>> = BTreeMap::new();
        let mut lacks: BTreeMap<PeopleRecordId, usize> = BTreeMap::new();
        for (&id, record) in records.iter().filter(|(id, _)| **id != first) {
            lacks.insert(id, record.knew.len());
            for &knew in &record.knew {
                builds_on.entry(knew).or_default().push(id);
            }
        }
        let mut next = vec![first];
        while let Some(found) = next.pop() {
            for id in builds_on.remove(&found).unwrap_or_default() {
                let Some(lacking) = lacks.get_mut(&id) else { continue };
                *lacking -= 1;
                if *lacking == 0
                    && let Some(record) = records.get(&id)
                {
                    known.insert(id, record);
                    next.push(id);
                }
            }
        }
        Self { records: known }
    }

    /// The first owner's key slot, by a record signed with their key `founder`: of several that name one, the one with the lowest id.
    fn founders_slot(&self, founder: &PublicKey) -> Option<KeySlotHash> {
        let signed = self.records.values().filter(|record| record.signer == *founder);
        signed.into_iter().find_map(|record| match record.change {
            PeopleChange::KeySlotMade { key_slot } => Some(key_slot),
            _ => None,
        })
    }

    /// The records signed with `signer` that no other of theirs names.
    fn heads_by(&self, signer: &PublicKey) -> BTreeSet<PeopleRecordId> {
        let theirs = || self.records.iter().filter(|(_, record)| record.signer == *signer);
        let named: BTreeSet<_> = theirs().flat_map(|(_, record)| &record.knew).collect();
        theirs().map(|(id, _)| *id).filter(|id| !named.contains(id)).collect()
    }
}

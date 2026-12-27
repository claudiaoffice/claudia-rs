//! The list of a document's users, worked out from its people records.

use std::collections::BTreeMap;

use super::{PeopleChange, PeopleRecord, PublicKey, PublicKeys, Role};
use crate::replication::{AuthorId, Dot};
use crate::storage::{KeySlotHash, PeopleRecordId};

/// The people of a document as its records make them: the same on every device that has the same records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct People {
    first: PeopleRecordId,
    document: Dot,
    /// The first owner, who made the document; others may own it too one day (E2.13).
    founder: AuthorId,
    users: BTreeMap<AuthorId, User>,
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
}

impl std::fmt::Debug for User {
    /// Leaves the name out, so that it reaches no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("User").field("role", &self.role).finish_non_exhaustive()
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
        let founder = User {
            name: name.clone(),
            role: Role::Owner,
            keys: keys.clone(),
            key_slot: Known::from(first, founding, records).founders_slot(&keys.signing),
        };
        Some(Self {
            first,
            document: *document,
            founder: *user,
            users: BTreeMap::from([(*user, founder)]),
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

    /// Whether `key` is what a user signs with.
    #[must_use]
    pub fn sign_with(&self, key: &PublicKey) -> bool {
        self.users.values().any(|user| user.keys.signing == *key)
    }

    /// Every user, the founder first, then in the order of their ids.
    pub fn users(&self) -> impl Iterator<Item = (AuthorId, &User)> {
        let founder = self.users.get_key_value(&self.founder);
        let others = self.users.iter().filter(|(id, _)| **id != self.founder);
        founder.into_iter().chain(others).map(|(&id, user)| (id, user))
    }
}

/// The records that build on the document's first one with nothing missing in between.
struct Known<'a> {
    records: BTreeMap<PeopleRecordId, &'a PeopleRecord>,
}

impl<'a> Known<'a> {
    fn from(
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
            PeopleChange::Founded { .. } => None,
        })
    }
}

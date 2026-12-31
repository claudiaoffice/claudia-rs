//! Who came in with a one-time code (D3195, D3208): worked out for each name from the invitations under it, who accepted them, and
//! what the owner's devices said of it. Everything here only ever grows: whoever is out stays out, whatever record comes later.

use std::collections::{BTreeMap, BTreeSet};

use super::{PeopleChange, PeopleRecord, PublicKey, PublicKeys, Role, User};
use crate::replication::{AuthorId, OpeningId};
use crate::storage::{KeySlotHash, PeopleRecordId, SpentCode, WhySpent};

/// Why somebody who came in with a code is no user, or no more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhyOut {
    /// The code was used twice before an owner's device had seen either: nobody can tell which of them was meant.
    UsedTwice,
    /// Somebody else had come in with the code.
    TakenByAnother,
    /// The owner made a new code meanwhile.
    Replaced,
}

/// How an invitation stands that nobody was confirmed for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvitationState {
    /// Its code was not used yet, as far as is known here.
    Open,
    /// Somebody came in with it, and waits for an owner's device to confirm them.
    Unconfirmed,
    /// Its code was used twice, and nobody got in.
    UsedTwice,
}

/// Somebody invited who is no confirmed user.
#[derive(Clone, PartialEq, Eq)]
pub struct InvitedPerson {
    /// What they will be called.
    pub name: String,
    /// What they will be allowed to do.
    pub role: Role,
    /// How it stands.
    pub state: InvitationState,
}

impl std::fmt::Debug for InvitedPerson {
    /// Leaves the name out, so that it reaches no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InvitedPerson")
            .field("role", &self.role)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

/// What became of a one-time code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeState {
    /// It opens the document for whoever comes first.
    Open(PeopleRecordId),
    /// Somebody came in with it.
    Used,
    /// A newer one took its place.
    Replaced,
}

/// What an owner's device has to say about who came in (D3195).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToDecide {
    /// One person used the code: they are to be confirmed.
    Confirm {
        /// The invitation.
        invitation: PeopleRecordId,
        /// Their record.
        acceptance: PeopleRecordId,
        /// Who they are.
        user: AuthorId,
    },
    /// Several did: the invitations are void.
    Void(BTreeSet<PeopleRecordId>),
}

/// An invitation, as its own record has it.
struct Invitation<'a> {
    name: &'a str,
    role: Role,
    keys: &'a PublicKeys,
    key_slot: KeySlotHash,
    locator: [u8; 32],
    replaces: &'a BTreeSet<PeopleRecordId>,
    /// Who accepted it, as their records say.
    accepted: Vec<Acceptance>,
}

/// Somebody who came in with a code.
#[derive(Debug)]
struct Acceptance {
    id: PeopleRecordId,
    user: User,
    author: AuthorId,
}

/// Every invitation of a document, by what the owner's devices said of them.
pub(super) struct CameIn<'a> {
    /// The invitations of each person, by their name as names are compared.
    people: BTreeMap<&'a str, BTreeMap<PeopleRecordId, Invitation<'a>>>,
    replaced: BTreeSet<PeopleRecordId>,
    voided: BTreeSet<PeopleRecordId>,
    /// Who was confirmed for each invitation.
    confirmed: BTreeMap<PeopleRecordId, BTreeSet<PeopleRecordId>>,
}

/// What becomes of everybody who came in with a code.
#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Outcome {
    pub(super) users: BTreeMap<AuthorId, User>,
    pub(super) out: BTreeMap<AuthorId, (User, WhyOut)>,
    pub(super) invited: Vec<InvitedPerson>,
    pub(super) to_decide: Vec<ToDecide>,
    /// The invitations a new code for each person takes the place of; none once somebody of that name is confirmed.
    pub(super) replaceable: BTreeMap<String, (InvitedPerson, BTreeSet<PeopleRecordId>)>,
    pub(super) codes: Vec<([u8; 32], CodeState)>,
    /// The slots of the invitations that let nobody in any more, and what became of their codes.
    pub(super) spent_slots: BTreeMap<KeySlotHash, SpentCode>,
    /// The slots of those that still do.
    pub(super) open_slots: BTreeSet<KeySlotHash>,
    /// The keys and roles of those that still do.
    pub(super) open_invitations: Vec<(PublicKeys, Role)>,
    /// The records of confirmed users that are not here, so that their keys are not known: those of how they came in.
    pub(super) lacking_acceptances: BTreeSet<PeopleRecordId>,
    /// The keys of everybody who came in with a code, and beside them those of the invitation, which their slot holds too.
    pub(super) came_in_by: BTreeMap<PublicKeys, PublicKeys>,
    /// What the holders of a code sign with, and how many came in with each.
    pub(super) codes_sign_with: BTreeMap<PublicKey, usize>,
}

impl std::fmt::Debug for Outcome {
    /// Leaves out the names a new code can be made for, so that they reach no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Outcome")
            .field("users", &self.users)
            .field("out", &self.out)
            .field("invited", &self.invited)
            .field("to_decide", &self.to_decide)
            .finish_non_exhaustive()
    }
}

impl<'a> CameIn<'a> {
    /// What `records` say, of which those signed with `owner` are an owner's.
    pub(super) fn of(records: &BTreeMap<PeopleRecordId, &'a PeopleRecord>, owner: &PublicKey) -> Self {
        let mut came_in = Self {
            people: BTreeMap::new(),
            replaced: BTreeSet::new(),
            voided: BTreeSet::new(),
            confirmed: BTreeMap::new(),
        };
        for (&id, record) in records.iter().filter(|(_, record)| record.signer == *owner) {
            came_in.owner_said(id, &record.change);
        }
        let locks_until = confirmed_until(records, owner);
        let mut accepting: BTreeMap<PeopleRecordId, Vec<(PeopleRecordId, &PeopleRecord)>> = BTreeMap::new();
        for (&id, &record) in records {
            if let PeopleChange::Accepted { invitation, .. } = record.change {
                accepting.entry(invitation).or_default().push((id, record));
            }
        }
        for (id, invitation) in came_in.people.values_mut().flatten() {
            let by = accepting.remove(id).unwrap_or_default();
            invitation.accepted = by
                .into_iter()
                .filter_map(|(id, record)| accepted(id, record, invitation, &locks_until))
                .collect();
        }
        came_in
    }

    fn owner_said(&mut self, id: PeopleRecordId, change: &'a PeopleChange) {
        match change {
            PeopleChange::Invited {
                name,
                compared_name,
                role,
                user: None,
                keys,
                key_slot,
                locator,
                replaces,
                ..
            } if *role != Role::Owner => {
                self.replaced.extend(replaces);
                let invitation = Invitation {
                    name,
                    role: *role,
                    keys,
                    key_slot: *key_slot,
                    locator: *locator,
                    replaces,
                    accepted: Vec::new(),
                };
                self.people.entry(compared_name).or_default().insert(id, invitation);
            }
            PeopleChange::Confirmed {
                invitation, acceptance, ..
            } => {
                self.confirmed.entry(*invitation).or_default().insert(*acceptance);
            }
            PeopleChange::Voided { invitations } => self.voided.extend(invitations),
            _ => {}
        }
    }

    /// What becomes of everybody.
    pub(super) fn outcome(&self) -> Outcome {
        let mut outcome = Outcome::default();
        let mut came: Vec<(AuthorId, User)> = Vec::new();
        for (compared, invitations) in &self.people {
            self.decide(compared, invitations, &mut came, &mut outcome);
        }
        // An id is made from a key, so only one key has it; two who came in under it are the same, and nobody can tell as whom.
        let mut under_one: BTreeMap<AuthorId, Vec<User>> = BTreeMap::new();
        for (author, user) in came {
            under_one.entry(author).or_default().push(user);
        }
        for (author, users) in under_one {
            let (mut sure, mut unsure): (Vec<_>, Vec<_>) = users.into_iter().partition(|user| user.confirmed);
            let of = if sure.is_empty() { &mut unsure } else { &mut sure };
            if of.len() == 1 {
                outcome.users.extend(of.pop().map(|user| (author, user)));
            }
        }
        outcome.out.retain(|author, _| !outcome.users.contains_key(author));
        outcome
    }

    /// Works out what becomes of those invited under one name.
    fn decide(
        &self,
        compared: &str,
        invitations: &BTreeMap<PeopleRecordId, Invitation<'a>>,
        came: &mut Vec<(AuthorId, User)>,
        outcome: &mut Outcome,
    ) {
        let mut candidates = Vec::new();
        let mut is_there = false;
        let mut standing = BTreeSet::new();
        for (&id, invitation) in invitations {
            let taken = self.is_taken(id, invitations);
            let spent =
                taken || self.replaced.contains(&id) || self.voided.contains(&id) || self.confirmed.contains_key(&id);
            if spent {
                let why = if self.replaced.contains(&id) {
                    WhySpent::Replaced
                } else {
                    WhySpent::Used
                };
                let locator = invitation.locator;
                let code = SpentCode { locator, why };
                outcome.spent_slots.insert(invitation.key_slot, code);
            } else {
                outcome.open_slots.insert(invitation.key_slot);
                standing.insert(id);
                outcome
                    .open_invitations
                    .push((invitation.keys.clone(), invitation.role));
            }
            if !taken {
                outcome
                    .lacking_acceptances
                    .extend(self.lacking_acceptance(id, invitation));
            }
            let used = spent || !invitation.accepted.is_empty();
            let state = match (self.replaced.contains(&id), used) {
                (true, _) => CodeState::Replaced,
                (false, true) => CodeState::Used,
                (false, false) => CodeState::Open(id),
            };
            outcome.codes.push((invitation.locator, state));
            *outcome
                .codes_sign_with
                .entry(invitation.keys.signing.clone())
                .or_default() += invitation.accepted.len();
            for by in &invitation.accepted {
                let keys = by.user.keys.clone();
                outcome.came_in_by.insert(keys, invitation.keys.clone());
                if let Some(why) = self.why_out(id, by, taken) {
                    outcome.out.insert(by.author, (by.user.clone(), why));
                    continue;
                }
                is_there |= by.user.confirmed;
                if !by.user.confirmed {
                    candidates.push((id, by));
                }
                came.push((by.author, by.user.clone()));
            }
        }
        if is_there {
            return;
        }
        match &candidates[..] {
            [] => {}
            [(invitation, by)] => outcome.to_decide.push(ToDecide::Confirm {
                invitation: *invitation,
                acceptance: by.id,
                user: by.author,
            }),
            _ => outcome.to_decide.push(ToDecide::Void(standing.clone())),
        }
        // The newest one says how the person is called now and what they may do; of several made at once, the lowest id.
        let newest = invitations.iter().find(|(id, _)| !self.replaced.contains(id));
        let Some((_, newest)) = newest else { return };
        let state = match (standing.is_empty(), candidates.is_empty()) {
            (true, _) => InvitationState::UsedTwice,
            (false, true) => InvitationState::Open,
            (false, false) => InvitationState::Unconfirmed,
        };
        let person = InvitedPerson {
            name: newest.name.to_owned(),
            role: newest.role,
            state,
        };
        let not_replaced = invitations.keys().filter(|id| !self.replaced.contains(id));
        let replaceable = (person.clone(), not_replaced.copied().collect());
        outcome.replaceable.insert(compared.to_owned(), replaceable);
        outcome.invited.push(person);
    }

    /// The record of who was confirmed for `invitation`, whose id is `id`, and would be a user if it were here.
    fn lacking_acceptance(&self, id: PeopleRecordId, invitation: &Invitation<'_>) -> Option<PeopleRecordId> {
        let counts = !self.replaced.contains(&id) && !self.voided.contains(&id);
        let confirmed = self.confirmed.get(&id).filter(|confirmed| confirmed.len() == 1);
        let mut confirmed = confirmed.into_iter().flatten().filter(|_| counts);
        confirmed
            .find(|&acceptance| invitation.accepted.iter().all(|by| by.id != *acceptance))
            .copied()
    }

    /// Why `by`, who accepted the invitation `id`, is out; `None` when they are in. `taken` says whether somebody was confirmed
    /// for another invitation that this one doesn't replace.
    fn why_out(&self, id: PeopleRecordId, by: &Acceptance, taken: bool) -> Option<WhyOut> {
        let confirmed_here = self.confirmed.get(&id);
        let another = taken || confirmed_here.is_some_and(|confirmed| confirmed.iter().any(|one| *one != by.id));
        if self.replaced.contains(&id) {
            Some(WhyOut::Replaced)
        } else if self.voided.contains(&id) || (another && by.user.confirmed) {
            Some(WhyOut::UsedTwice)
        } else if another {
            Some(WhyOut::TakenByAnother)
        } else {
            None
        }
    }

    /// Whether somebody was confirmed for another of `invitations`, all under one name, than `id`: not for one that `id` took
    /// the place of, directly or not, as the most recent code always counts.
    fn is_taken(&self, id: PeopleRecordId, invitations: &BTreeMap<PeopleRecordId, Invitation<'_>>) -> bool {
        let mut before = BTreeSet::from([id]);
        let mut walking = vec![id];
        while let Some(at) = walking.pop() {
            let replaces = invitations
                .get(&at)
                .into_iter()
                .flat_map(|invitation| invitation.replaces);
            walking.extend(replaces.filter(|replaced| before.insert(**replaced)));
        }
        invitations
            .keys()
            .any(|other| self.confirmed.contains_key(other) && !before.contains(other))
    }
}

/// Everybody who was confirmed, by their record, and how far their locks don't count: of two confirmations, as two devices of the
/// owner may make, the farther. Only what `owner` signed among `records` confirms anybody.
fn confirmed_until(
    records: &BTreeMap<PeopleRecordId, &PeopleRecord>,
    owner: &PublicKey,
) -> BTreeMap<PeopleRecordId, BTreeMap<OpeningId, u64>> {
    let mut confirmed: BTreeMap<_, BTreeMap<_, _>> = BTreeMap::new();
    for record in records.values().filter(|record| record.signer == *owner) {
        if let PeopleChange::Confirmed {
            acceptance,
            locks_until,
            ..
        } = &record.change
        {
            let known = confirmed.entry(*acceptance).or_default();
            for (&opening, &until) in locks_until {
                let known = known.entry(opening).or_default();
                *known = until.max(*known);
            }
        }
    }
    confirmed
}

/// Who came in by `record`, whose id is `id`; `None` when it isn't signed with the key that the slot of `invitation` holds.
fn accepted(
    id: PeopleRecordId,
    record: &PeopleRecord,
    invitation: &Invitation<'_>,
    confirmed: &BTreeMap<PeopleRecordId, BTreeMap<OpeningId, u64>>,
) -> Option<Acceptance> {
    let PeopleChange::Accepted {
        user, keys, key_slot, ..
    } = &record.change
    else {
        return None;
    };
    let confirmed = confirmed.get(&id);
    (record.signer == invitation.keys.signing).then(|| Acceptance {
        id,
        author: *user,
        user: User {
            name: invitation.name.to_owned(),
            role: invitation.role,
            keys: keys.clone(),
            key_slot: Some(*key_slot),
            confirmed: confirmed.is_some(),
            locks_until: confirmed.cloned().unwrap_or_default(),
        },
    })
}

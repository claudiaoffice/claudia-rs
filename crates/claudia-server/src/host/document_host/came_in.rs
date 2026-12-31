//! The document host's core, for inviting and who comes in (D3195, D3208): an owner's device makes the invitations, and says
//! of everybody who used a code whether they are in. Every device drops the slots of codes that let nobody in any more.

use std::collections::{BTreeMap, BTreeSet};

use claudia_core::people::{People, PeopleChange, PeopleRecord, PublicKeys, Role, ToDecide};
use claudia_core::replication::{AuthorId, OpeningId, Replica};
use claudia_core::storage::{DroppedKeySlot, KeySlotHash, PeopleRecordId, SealedKeySlot, Store};
use claudia_encrypt::{Secret, compared_name, cost_of, sha256, unused_beside, unused_key_slot};

use super::people::Most;
use super::{DocumentHost, HostNow, HostOutput};
use crate::Error;
use crate::host::connections::{ConnectionEvent, ConnectionKey};
use crate::host::people::PeopleBytes;
use crate::people_records;
use crate::sealed::hashes_of;

/// Whom an owner invites.
#[derive(Clone, PartialEq, Eq)]
pub enum Invitee {
    /// Somebody new.
    New {
        /// What they will be called, for good.
        name: String,
        /// What they may do: not own the document.
        role: Role,
    },
    /// Somebody invited before under this name, who gets a new code: the older ones stop working.
    Again(String),
}

impl std::fmt::Debug for Invitee {
    /// Leaves the name out, so that it reaches no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let again = matches!(self, Self::Again(_));
        f.debug_struct("Invitee").field("again", &again).finish_non_exhaustive()
    }
}

/// What an invitation is made of beside whom it is for: made where it holds up no document, as Argon2id is slow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadeInvitation {
    /// The public keys of the invitation, whose private halves its slot holds.
    pub keys: PublicKeys,
    /// The slot their name and the code open.
    pub key_slot: Vec<u8>,
    /// Its locator.
    pub locator: [u8; 32],
    /// The secret in the slot, which the keys of the newest epochs are sealed for as the invitation is made.
    pub secret: Secret,
}

/// Whom an invitation is for, as the document has them.
struct Invited {
    name: String,
    role: Role,
    replaces: BTreeSet<PeopleRecordId>,
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Whether `invitee` can be invited now, the name their code goes with, and the document's first people record.
    ///
    /// # Errors
    ///
    /// [`Error::NotAllowed`] when no owner is signed in; [`Error::NameTaken`] when somebody is called so, or invited;
    /// [`Error::NobodyInvited`] for a new code when nobody is invited under the name, or they came in meanwhile;
    /// [`Error::NoUserName`] for a name nobody can have.
    pub fn may_invite(&self, invitee: &Invitee) -> Result<(String, PeopleRecordId), Error> {
        let first = self.people().map(People::first_record).ok_or(Error::NotAllowed)?;
        self.invited(invitee).map(|invited| (invited.name, first))
    }

    fn invited(&self, invitee: &Invitee) -> Result<Invited, Error> {
        let owner = self.own().is_some_and(|user| user.role == Role::Owner);
        let people = self.people().filter(|_| owner).ok_or(Error::NotAllowed)?;
        match invitee {
            Invitee::New { role: Role::Owner, .. } => Err(Error::NotAllowed),
            Invitee::New { name, role } => {
                let name = name.trim();
                if !people_records::is_a_name(name) {
                    return Err(Error::NoUserName);
                }
                let compared = compared_name(name);
                let is_called_so = people.users().any(|(_, user)| compared_name(&user.name) == compared);
                if is_called_so || people.replaceable(&compared).is_some() {
                    return Err(Error::NameTaken);
                }
                Ok(Invited {
                    name: name.to_owned(),
                    role: *role,
                    replaces: BTreeSet::new(),
                })
            }
            Invitee::Again(name) => {
                let replaceable = people.replaceable(&compared_name(name));
                let (person, replaces) = replaceable.ok_or(Error::NobodyInvited)?;
                Ok(Invited {
                    name: person.name.clone(),
                    role: person.role,
                    replaces: replaces.clone(),
                })
            }
        }
    }

    /// Invites `invitee` with what was `made` for them at `now`: stored before it is answered, so before anybody is told the
    /// code.
    ///
    /// # Errors
    ///
    /// As [`may_invite`](Self::may_invite), as somebody may have been invited meanwhile; [`Error::StoreFailed`] when it could
    /// not be stored; otherwise when the system gives no random numbers.
    pub fn invite(&mut self, invitee: &Invitee, made: MadeInvitation, now: HostNow) -> Result<HostOutput, Error> {
        let Invited { name, role, replaces } = self.invited(invitee)?;
        let lines = self.own_entries(&made.secret)?;
        let change = PeopleChange::Invited {
            compared_name: compared_name(&name),
            name,
            role,
            user: None,
            keys: made.keys,
            key_slot: KeySlotHash(sha256(&made.key_slot)),
            locator: made.locator,
            replaces,
            opens: hashes_of(&lines),
        };
        let record = self.signed_by_the_owner(change)?;
        let output = self.take_in_order(made.key_slot, lines.into_values().collect(), record, now);
        if self.write_failed {
            return Err(Error::StoreFailed);
        }
        Ok(output)
    }

    /// The lines that give the keys of the newest epochs to whoever has `secret` in their slot.
    fn own_entries(&self, secret: &Secret) -> Result<BTreeMap<PeopleRecordId, Vec<u8>>, Error> {
        let signed_in = self.signed_in().ok_or(Error::NotAllowed)?;
        let (Some(part), Some(epochs)) = (&signed_in.part, &signed_in.epochs) else {
            return Err(Error::NotAllowed);
        };
        epochs.own_entries(part, secret).map_err(Error::Cryptography)
    }

    /// Takes in a slot made here, `epoch_keys`, the lines that give keys to who has it, and the record that names both: in this order, so that a
    /// crash in between leaves what nobody knows of, never a code that opens nothing.
    pub fn take_in_order(
        &mut self,
        key_slot: Vec<u8>,
        epoch_keys: Vec<Vec<u8>>,
        record: Vec<u8>,
        now: HostNow,
    ) -> HostOutput {
        let slot = PeopleBytes {
            key_slots: vec![key_slot],
            ..PeopleBytes::default()
        };
        let record = PeopleBytes {
            epoch_keys,
            records: vec![record],
            ..PeopleBytes::default()
        };
        // Within the limits, as both are made here.
        let mut output = self.take_people(None, slot, now).unwrap_or_default();
        if !self.write_failed {
            output.extend(self.take_people(None, record, now).unwrap_or_default());
        }
        output
    }

    /// `change` as a record of the owner who is signed in, that builds on every record of an owner's here, sealed for the newest epochs.
    pub(super) fn signed_by_the_owner(&self, change: PeopleChange) -> Result<Vec<u8>, Error> {
        let signed_in = self.signed_in().ok_or(Error::NotAllowed)?;
        let signing = signed_in.signing.as_ref().ok_or(Error::NotAllowed)?;
        let record = PeopleRecord {
            signer: people_records::public_key(signing),
            knew: signed_in.people.owners_heads().clone(),
            change,
        };
        let (Some(part), Some(epochs)) = (&signed_in.part, &signed_in.epochs) else {
            return Err(Error::NotAllowed);
        };
        let sealed = epochs.seal(part, &record, signing).map_err(Error::Cryptography)?;
        sealed.ok_or(Error::NotAllowed)
    }

    /// Does what the people of the document ask of this device, and returns what goes to the connections: where an owner is
    /// signed in, it says who came in; then the slots of codes that are spent go, and who lacks keys gets them: at once if `at_once`, or if
    /// this device said something, otherwise in a while, as others may do it as well.
    pub(super) fn answer_the_people(&mut self, at_once: bool, now: HostNow) -> Vec<(ConnectionKey, ConnectionEvent)> {
        let mut news = PeopleBytes::default();
        self.say_who_came_in(&mut news);
        if !self.write_failed {
            let tidied = self.tidy_key_slots(&mut news);
            self.close_if_not_kept(&tidied);
        }
        if !self.write_failed {
            if at_once || !news.records.is_empty() {
                self.give_keys(&mut news);
            } else {
                self.give_keys_in_a_while(now);
            }
        }
        self.to_subscribed_to_people(None, news)
    }

    /// Confirms everybody who alone used a code, and voids the invitations whose code several used (D3195), while an owner is
    /// signed in here: added to `news`.
    fn say_who_came_in(&mut self, news: &mut PeopleBytes) {
        if self.own().is_none_or(|user| user.role != Role::Owner) {
            return;
        }
        let to_decide = self.people().map_or_default(|people| people.to_decide().to_vec());
        for decide in to_decide {
            let change = match decide {
                // Somebody under the id of a user who is there already is no other than them.
                ToDecide::Confirm { user, .. } if self.is_confirmed(user) => continue,
                ToDecide::Confirm {
                    invitation,
                    acceptance,
                    user,
                } => PeopleChange::Confirmed {
                    invitation,
                    acceptance,
                    locks_until: self.last_lock_entries_of(user),
                },
                ToDecide::Void(invitations) => PeopleChange::Voided { invitations },
            };
            let Ok(record) = self.signed_by_the_owner(change) else {
                // No key here, or no random numbers: another device of the owner says it, or this one at the next start.
                return;
            };
            let people = PeopleBytes {
                records: vec![record],
                ..PeopleBytes::default()
            };
            let kept = self.keep_people(people, Most::ANY, news);
            self.close_if_not_kept(&kept);
            if kept.is_err() {
                return;
            }
        }
    }

    fn is_confirmed(&self, user: AuthorId) -> bool {
        self.people()
            .and_then(|people| people.user(user))
            .is_some_and(|user| user.confirmed)
    }

    /// The last claim or release of `user` here, for each opening of theirs.
    fn last_lock_entries_of(&self, user: AuthorId) -> BTreeMap<OpeningId, u64> {
        let mut last = BTreeMap::new();
        let entries = self.replica().map_or_default(Replica::lock_entries);
        for entry in entries.into_iter().filter(|entry| entry.author == user) {
            let known = last.entry(entry.id.opening).or_default();
            *known = entry.id.counter.max(*known);
        }
        last
    }

    /// Drops the slots of invitations that let nobody in any more, for good (D3203), and keeps the number of slots a multiple
    /// of 8 with unused ones (D3194): their numbers go up with the slots the records ever named, so that every device has the
    /// same, and one dropped is never needed again.
    fn tidy_key_slots(&mut self, news: &mut PeopleBytes) -> Result<(), S::Error> {
        let kept = self.store().people()?;
        let Some(people) = self.people() else {
            return Ok(());
        };
        let gone = &kept.dropped_key_slots;
        let spent = people
            .spent_slots()
            .iter()
            .map(|(&hash, &code)| DroppedKeySlot { hash, code: Some(code) });
        let mut to_drop: Vec<DroppedKeySlot> = spent.filter(|slot| !gone.contains_key(&slot.hash)).collect();
        let (named, of_use) = people.slots_named();
        let part = self.signed_in().and_then(|signed_in| signed_in.part.as_ref());
        let secret = part.and_then(|part| Some(part.read().first_epoch(people)?.unused_slots_secret()));
        let founders = people.user(people.founder()).and_then(|user| user.key_slot);
        let founders = kept.key_slots.iter().find(|slot| Some(slot.hash) == founders);
        let mut to_add = Vec::new();
        if let (Some(cost), Some(secret)) = (founders.and_then(|slot| cost_of(&slot.bytes)), secret) {
            let unused = |number: usize| {
                let bytes = unused_key_slot(&secret, cost, number as u64);
                SealedKeySlot {
                    hash: KeySlotHash(sha256(&bytes)),
                    bytes,
                }
            };
            let from = named.saturating_sub(1);
            to_drop.extend(
                (0..from)
                    .map(unused)
                    .map(|slot| DroppedKeySlot {
                        hash: slot.hash,
                        code: None,
                    })
                    .filter(|slot| !gone.contains_key(&slot.hash)),
            );
            to_add.extend((from..from + unused_beside(of_use)).map(unused));
        }
        if !to_drop.is_empty() {
            self.keeper_mut().drop_key_slots(&to_drop)?;
        }
        for slot in to_add {
            let bytes = slot.bytes.clone();
            if self.keeper_mut().add_key_slot(slot)? {
                news.key_slots.push(bytes);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

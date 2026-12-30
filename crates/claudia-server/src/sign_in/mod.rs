//! Signing in (Taiga #1215, D3194, D3206): a name and a password open a key slot of the document, and the slot says who they
//! are; the document's host then lets them in as that user. One user is signed in to a document until the program stops.

pub(crate) mod invitations;
mod new_user;
mod one_time_code;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use claudia_core::people::User;
use claudia_core::replication::AuthorId;
use claudia_core::storage::{KeptPeople, KeySlotHash, PeopleRecordId, Store};
use claudia_encrypt::{KeySlotContent, KeySlotTry, PasswordCost, Recognised, Recogniser, open_key_slot};

use crate::documents::{Documents, blocking};
use crate::error::Error;
use crate::host::{AttachedWindow, SlotHolder};
use crate::people_records;
use crate::program::DocumentId;

pub use new_user::{Founder, may_be_chosen, salt_of};
pub use one_time_code::OneTimeCode;

/// Who is signed in to which document in this run of the program, and how a new user's password is kept.
#[derive(Debug)]
pub(crate) struct SignIns {
    /// What Argon2id costs in the slots made here.
    cost: PasswordCost,
    recogniser: OnceLock<Recogniser>,
    signed_in: Mutex<HashMap<DocumentId, SignedIn>>,
    /// Held while a name and a password are tried: Argon2id takes much memory, so never two at once.
    trying: tokio::sync::Mutex<()>,
}

/// Somebody signed in to a document.
#[derive(Debug)]
struct SignedIn {
    holder: SlotHolder,
    /// The slot that opened.
    slot: KeySlotHash,
    /// Their name and password, as they are recognised.
    recognised: Recognised,
}

impl Default for SignIns {
    fn default() -> Self {
        Self {
            cost: PasswordCost::VERSION_1,
            recogniser: OnceLock::new(),
            signed_in: Mutex::default(),
            trying: tokio::sync::Mutex::default(),
        }
    }
}

impl SignIns {
    /// Who is signed in to `document`; `None` when nobody is.
    pub(crate) fn of(&self, document: DocumentId) -> Option<SlotHolder> {
        self.signed_in()
            .get(&document)
            .map(|signed_in| signed_in.holder.clone())
    }

    fn recognised(&self, name: &str, password: &str) -> Result<Recognised, Error> {
        if self.recogniser.get().is_none() {
            // Of two drawn at once, the first is kept.
            let _ = self.recogniser.set(Recogniser::draw().map_err(Error::Cryptography)?);
        }
        let recogniser = self.recogniser.get().ok_or(Error::WrongNameOrPassword)?;
        Ok(recogniser.of(name, password))
    }

    /// Who is signed in to `document`, if it was with this name and password, and their slot is still one of `slots`.
    fn again(&self, document: DocumentId, recognised: Recognised, people: &KeptPeople) -> Option<SlotHolder> {
        let signed_in = self.signed_in();
        let before = signed_in.get(&document)?;
        let slot_is_here = people.key_slots.iter().any(|slot| slot.hash == before.slot);
        (before.recognised == recognised && slot_is_here).then(|| before.holder.clone())
    }

    /// Forgets who is signed in to `document` when they are out of it by `people` and `who` is somebody else who is not, and
    /// takes their place (D3211).
    fn make_way(&self, document: DocumentId, who: &SlotHolder, people: &KeptPeople) {
        let before = self.of(document).filter(|before| before != who && !is_out(who, people));
        if before.is_some_and(|before| is_out(&before, people)) {
            self.signed_in().remove(&document);
        }
    }

    fn remember(&self, document: DocumentId, signed_in: SignedIn) {
        self.signed_in().insert(document, signed_in);
    }

    /// Who is signed in, also after a thread panicked holding them: each change to them is whole.
    fn signed_in(&self) -> MutexGuard<'_, HashMap<DocumentId, SignedIn>> {
        self.signed_in.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<S: Store + Send + 'static> Documents<S>
where
    S::Error: Send + Sync + 'static,
{
    /// These documents, the passwords of new users kept at `cost`, as for tests; version 1's cost (D3192) otherwise.
    #[must_use]
    pub fn with_password_cost(mut self, cost: PasswordCost) -> Self {
        self.sign_ins.cost = cost;
        self
    }

    /// Opens the document `id` in a window for the user called `name`, whose password is `password`: they are signed in to it
    /// until the program stops (D3188). The first time takes about half a second, as Argon2id is slow on purpose; from then on
    /// the same name and password are recognised.
    ///
    /// # Errors
    ///
    /// [`Error::WrongNameOrPassword`], which says no more than that; [`Error::SignedInAsAnother`] when somebody else is
    /// signed in to the document in this run; [`Error::MadeByOlderVersion`] when it has no people records; otherwise when the
    /// document cannot be opened: its folder, its store or its replica cannot be opened, which stays so until
    /// the program restarts or the file changes; [`Error::FileChanging`] when its file has just changed, or is still being
    /// written; [`Error::SeveralFiles`] when it has several files and the person has chosen none (D3229);
    /// [`Error::NoSuchDocument`] when the working folder has no document `id`, for which nothing is made; for a
    /// document that is being fetched, only once no connection caught up within ten seconds (D3190, D3212); [`Error::StoreFailed`] when
    /// a write to its store failed in this run (D3093); [`Error::DocumentHostEnded`] when the document host ended before it
    /// answered, and a new one did too, as when it panics as it opens; [`Error::Stopping`] once the program stops.
    pub async fn open_as(&self, id: DocumentId, name: &str, password: &str) -> Result<AttachedWindow, Error> {
        let recognised = self.sign_ins.recognised(name, password)?;
        let people = self.kept_people(id).await?;
        if let Some(holder) = self.sign_ins.again(id, recognised, &people) {
            return self.attach(id, holder, true).await;
        }
        let _one_at_a_time = self.sign_ins.trying.lock().await;
        // Two windows that come at once, as after a restart, need it done only once.
        if let Some(holder) = self.sign_ins.again(id, recognised, &people) {
            return self.attach(id, holder, true).await;
        }
        if people.records.is_empty() {
            return Err(Error::MadeByOlderVersion);
        }
        let (typed_name, typed_password) = (name.to_owned(), password.to_owned());
        let (holder, slot) = blocking(move || {
            let slots: Vec<&[u8]> = people.key_slots.iter().map(|slot| slot.bytes.as_slice()).collect();
            let tried = open_key_slot(&slots, salt_of(id), &typed_name, &typed_password);
            let KeySlotTry::Opened { slots: opened, .. } = tried.map_err(Error::Cryptography)? else {
                return Err(Error::WrongNameOrPassword);
            };
            let (slot, holder) = holder_among(opened, &people).ok_or(Error::WrongNameOrPassword)?;
            Ok((holder, people.key_slots[slot].hash))
        })
        .await?;
        let window = self.attach_first(id, &holder).await?;
        self.sign_ins.remember(
            id,
            SignedIn {
                holder,
                slot,
                recognised,
            },
        );
        Ok(window)
    }

    /// Attaches the first window of `holder` to the document `id`, in place of who is signed in to it, if they are out (D3195).
    async fn attach_first(&self, id: DocumentId, holder: &SlotHolder) -> Result<AttachedWindow, Error> {
        let people = self.kept_people(id).await?;
        self.sign_ins.make_way(id, holder, &people);
        self.attach(id, holder.clone(), true).await
    }

    /// Makes the first user of the new document `id`, called `name`, who opens it with `password`, and signs them in: see
    /// [`Founder::of`].
    pub(crate) async fn found(&self, id: DocumentId, name: &str, password: &str) -> Result<Founder, Error> {
        let recognised = self.sign_ins.recognised(name, password)?;
        let _one_at_a_time = self.sign_ins.trying.lock().await;
        let (name, password, cost) = (name.to_owned(), password.to_owned(), self.sign_ins.cost);
        let founder = blocking(move || Founder::of(id, &name, &password, cost)).await;
        let founder = founder.map_err(Error::Cryptography)?;
        self.sign_ins.remember(
            id,
            SignedIn {
                holder: founder.holder(),
                slot: founder.key_slot,
                recognised,
            },
        );
        Ok(founder)
    }
}

/// Whose slot of those `opened` by one name and password lets them in, and its place: a user's by `people`, else that of who
/// came in with a code and is out, which they are told. `None` when the records know none of them, or name other keys, as
/// anybody can add a slot, and a crash can leave one of somebody whose record was not stored (D3210).
fn holder_among(opened: Vec<(usize, KeySlotContent)>, people: &KeptPeople) -> Option<(usize, SlotHolder)> {
    let mut out = None;
    for (slot, content) in opened {
        let holder = SlotHolder {
            user: AuthorId(content.user),
            first_people_record: PeopleRecordId(content.first_people_record),
            signing: Arc::new(content.signing),
        };
        let Some(people) = people_records::people_of(holder.first_people_record, &people.records) else {
            continue;
        };
        let same_key = |user: &User| user.keys.signing.0 == holder.signing.public().0;
        if people.user(holder.user).is_some_and(same_key) {
            return Some((slot, holder));
        }
        if people.out(holder.user).is_some_and(|(user, _)| same_key(user)) {
            out = Some((slot, holder));
        }
    }
    out
}

/// Whether `who` came in with a code and is out by `people`.
fn is_out(who: &SlotHolder, people: &KeptPeople) -> bool {
    let people = people_records::people_of(who.first_people_record, &people.records);
    people.is_some_and(|people| people.out(who.user).is_some())
}

#[cfg(test)]
mod tests {
    use claudia_core::people::{PeopleChange, PeopleRecord, Role};
    use claudia_core::replication::{Dot, OpeningId};
    use claudia_core::storage::{SealedKeySlot, SealedPeopleRecord};

    use super::*;

    /// Without it, every window would wait for Argon2id. It holds only for the name and the password that opened the slot, in
    /// the document they opened, and while the slot is there.
    #[test]
    fn who_signed_in_is_recognised_without_trying_their_password_again() {
        let document = |counter| {
            DocumentId::of_creating_step(Dot {
                opening: OpeningId::from_random(9),
                counter,
            })
        };
        let slots = |slots: &[u8]| KeptPeople {
            records: Vec::new(),
            key_slots: slots
                .iter()
                .map(|&slot| SealedKeySlot {
                    hash: KeySlotHash([slot; 32]),
                    bytes: Vec::new(),
                })
                .collect(),
            dropped_key_slots: std::collections::BTreeSet::new(),
        };
        let sign_ins = SignIns::default();
        let typed = |name, password| sign_ins.recognised(name, password).unwrap();
        let holder = SlotHolder {
            user: AuthorId(7),
            first_people_record: PeopleRecordId([1; 32]),
            signing: Arc::new(claudia_encrypt::SigningKeyPair::draw().unwrap()),
        };
        let ana = typed("Ana", "Thesis-2027");
        assert_eq!(sign_ins.again(document(1), ana, &slots(&[2])), None);
        let signed_in = SignedIn {
            holder: holder.clone(),
            slot: KeySlotHash([2; 32]),
            recognised: ana,
        };
        sign_ins.remember(document(1), signed_in);
        let again = |at, typed, there: &[u8]| sign_ins.again(document(at), typed, &slots(there));
        assert_eq!(again(1, typed(" ana", "Thesis-2027"), &[1, 2]), Some(holder));
        assert_eq!(again(1, typed("Ana", "Thesis-2028"), &[1, 2]), None);
        assert_eq!(again(1, ana, &[1]), None, "her slot is gone");
        assert_eq!(again(2, ana, &[2]), None, "another document");
    }

    /// Two came in with one code, and Ana's device voided it. Neither takes the other's place, which a document host started
    /// again would give them; Ana does.
    #[test]
    fn who_is_out_takes_nobodys_place() {
        let id = DocumentId::of_creating_step(Dot {
            opening: OpeningId::from_random(9),
            counter: 1,
        });
        let cost = PasswordCost::cheap();
        let founder = Founder::of(id, "Ana", "Thesis-2027", cost).unwrap();
        let ana = founder.holder();
        let mut people = KeptPeople {
            records: Vec::new(),
            key_slots: Vec::new(),
            dropped_key_slots: std::collections::BTreeSet::new(),
        };
        let keep = |people: &mut KeptPeople, bytes: Vec<u8>| {
            let id = people_records::id_of(&bytes);
            people.records.push(SealedPeopleRecord { id, bytes });
            id
        };
        for record in founder.people.records.clone() {
            keep(&mut people, record);
        }
        let says = |knew: PeopleRecordId, change| {
            let record = PeopleRecord {
                signer: people_records::public_key(&ana.signing),
                knew: [knew].into(),
                change,
            };
            people_records::signed(&record, &ana.signing).unwrap()
        };
        let (code, made) = invitations::invitation(id, ana.first_people_record, "Ben", cost).unwrap();
        let slot = KeySlotHash(claudia_encrypt::sha256(&made.key_slot));
        people.key_slots.push(SealedKeySlot {
            hash: slot,
            bytes: made.key_slot,
        });
        let invited = PeopleChange::Invited {
            name: "Ben".to_owned(),
            compared_name: "ben".to_owned(),
            role: Role::Editor,
            user: None,
            keys: made.keys,
            key_slot: slot,
            locator: made.locator,
            replaces: [].into(),
            opens: [].into(),
        };
        let invitation = keep(&mut people, says(ana.first_people_record, invited));
        let [one, other] = ["Garden-2028", "Garden-2029"]
            .map(|password| invitations::come_in(id, &people, "Ben", &code, password, cost).unwrap());
        keep(&mut people, one.record);
        keep(&mut people, other.record);
        let voided = PeopleChange::Voided {
            invitations: [invitation].into(),
        };
        keep(&mut people, says(invitation, voided));
        assert!(is_out(&one.holder, &people) && is_out(&other.holder, &people) && !is_out(&ana, &people));

        let sign_ins = SignIns::default();
        let recognised = sign_ins.recognised("Ben", "Garden-2028").unwrap();
        let holder = one.holder.clone();
        sign_ins.remember(
            id,
            SignedIn {
                holder,
                slot,
                recognised,
            },
        );
        sign_ins.make_way(id, &other.holder, &people);
        assert_eq!(sign_ins.of(id), Some(one.holder));
        sign_ins.make_way(id, &ana, &people);
        assert_eq!(sign_ins.of(id), None);
    }
}

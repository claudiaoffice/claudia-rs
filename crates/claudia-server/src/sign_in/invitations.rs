//! Inviting somebody with a one-time code, and coming in with one (Taiga #1214, D3195): what needs keys and Argon2id, which is
//! done where it holds up no document. Whether somebody may be invited, and what is kept, is the document host's.

use std::sync::Arc;

use claudia_core::people::{CodeState, PeopleChange, PeopleRecord};
use claudia_core::storage::{KeptPeople, KeySlotHash, PeopleRecordId, Store};
use claudia_encrypt::{KeySlotKey, KeySlotTry, PasswordCost, SignedKind, compared_name, open_key_slot, sha256};

use super::new_user::NewKeys;
use super::{OneTimeCode, SignedIn, is_out, may_be_chosen, salt_of};
use crate::documents::{Documents, blocking};
use crate::error::{Error, UserName};
use crate::host::{AttachedWindow, Invitee, MadeInvitation, PeopleRequests, SlotHolder};
use crate::people_records;
use crate::program::DocumentId;

/// Somebody who came in with a code: what is kept of it in the document, and who they are.
pub(crate) struct CameIn {
    pub(crate) holder: SlotHolder,
    pub(crate) key_slot: Vec<u8>,
    pub(crate) record: Vec<u8>,
}

impl<S: Store + Send + 'static> Documents<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Invites `invitee` to a document, asked over `requests` of a window of it, and returns their one-time code, once the
    /// invitation is stored. It is kept nowhere: it can be shown this once. As slow as Argon2id.
    ///
    /// # Errors
    ///
    /// [`Error::NotAllowed`] when no owner is signed in; [`Error::NameTaken`] when somebody is called so, or invited;
    /// [`Error::NobodyInvited`] for a new code when nobody waits under the name; [`Error::NoUserName`] for a name nobody can
    /// have; [`Error::StoreFailed`] when it could not be kept; [`Error::DocumentHostEnded`]; or when the system gives no random
    /// numbers or no memory.
    pub async fn invite(&self, requests: PeopleRequests, invitee: Invitee) -> Result<OneTimeCode, Error> {
        let _one_at_a_time = self.sign_ins.trying.lock().await;
        let (name, first) = requests.may_invite(invitee.clone()).await?;
        let (document, cost) = (requests.document(), self.sign_ins.cost);
        let made = blocking(move || invitation(document, first, &name, cost)).await;
        let (code, made) = made.map_err(Error::Cryptography)?;
        requests.invite(invitee, made).await?;
        Ok(code)
    }

    /// Opens the document `id` in a window for somebody invited to it as `name`, with their one-time code `code`: from now on they
    /// open it with `password`, which they choose. Every other device takes what they write once an owner's device confirmed
    /// them (D3195).
    ///
    /// # Errors
    ///
    /// [`Error::WeakPassword`] when the password is too easy to guess: the code is not used up then. [`Error::CodeWrong`],
    /// [`Error::CodeUsed`] and [`Error::CodeReplaced`] when it lets nobody in; [`Error::SignedInAsAnother`] when somebody else is
    /// signed in to the document in this run, which leaves the code unused too; otherwise as
    /// [`open_as`](Self::open_as).
    pub async fn open_with_code(
        &self,
        id: DocumentId,
        name: &str,
        code: &str,
        password: &str,
    ) -> Result<AttachedWindow, Error> {
        if !may_be_chosen(password) {
            return Err(Error::WeakPassword);
        }
        let code = OneTimeCode::typed(code).ok_or(Error::CodeWrong)?;
        let recognised = self.sign_ins.recognised(name, password)?;
        let _one_at_a_time = self.sign_ins.trying.lock().await;
        // Asked for only now: of two windows that come with one code, the second finds it used.
        let people = self.kept_people(id).await?;
        if people.records.is_empty() {
            return Err(Error::MadeByOlderVersion);
        }
        let another = self.sign_ins.of(id).filter(|before| !is_out(before, &people));
        let another = another.map(|before| name_of(&before, &people));
        // Somebody who tries their code again where they are signed in is told of the code, not of themselves.
        if let Some(another) = another
            .clone()
            .filter(|another| compared_name(another) != compared_name(name))
        {
            return Err(Error::SignedInAsAnother(UserName(another)));
        }
        let (name, password, cost) = (name.to_owned(), password.to_owned(), self.sign_ins.cost);
        let came_in = blocking(move || come_in(id, &people, &name, &code, &password, cost)).await?;
        if let Some(another) = another {
            return Err(Error::SignedInAsAnother(UserName(another)));
        }
        let CameIn {
            holder,
            key_slot,
            record,
        } = came_in;
        let slot = KeySlotHash(sha256(&key_slot));
        self.keep_who_came_in(id, key_slot, record).await?;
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
}

/// A new code for `name` at `cost`, in the document `id` whose first people record is `first`, and what the invitation is made
/// of: keys of its own in a slot that the name and the code open.
pub(crate) fn invitation(
    id: DocumentId,
    first: PeopleRecordId,
    name: &str,
    cost: PasswordCost,
) -> Result<(OneTimeCode, MadeInvitation), claudia_encrypt::Error> {
    let code = OneTimeCode::draw()?;
    let keys = NewKeys::draw()?;
    let public = keys.public.clone();
    let (content, _) = keys.into_content(first)?;
    let key = KeySlotKey::derive(salt_of(id), name, code.secret(), cost)?;
    let made = MadeInvitation {
        keys: public,
        key_slot: key.seal(&content)?,
        locator: key.locator(),
    };
    Ok((code, made))
}

/// Comes in to the document `id`, whose people are `kept`, as `name` with `code`: with new keys, in a slot of their own that
/// `password` opens.
pub(crate) fn come_in(
    id: DocumentId,
    kept: &KeptPeople,
    name: &str,
    code: &OneTimeCode,
    password: &str,
    cost: PasswordCost,
) -> Result<CameIn, Error> {
    let slots: Vec<&[u8]> = kept.key_slots.iter().map(|slot| slot.bytes.as_slice()).collect();
    let tried = open_key_slot(&slots, salt_of(id), name, code.secret()).map_err(Error::Cryptography)?;
    let (opened, locator) = match tried {
        KeySlotTry::Opened { slots, key } => (slots, key.locator()),
        // The slot of a code used or replaced is dropped; its invitation still says what became of it.
        KeySlotTry::NoneOpened { locators } => return Err(why_no_slot(id, kept, &locators)),
    };
    // Whoever knows the code can add a slot it opens; of several, the one of an open invitation counts.
    let mut why = Error::CodeWrong;
    let mut open = None;
    for (_, content) in opened {
        let first = PeopleRecordId(content.first_people_record);
        let people = people_records::people_of(first, &kept.records);
        let people = people.filter(|people| people.document() == id.creating_step());
        match people.and_then(|people| people.code(&locator)) {
            Some(CodeState::Open(invitation)) => open = Some((first, invitation, content)),
            other => why = refusal(other),
        }
    }
    let Some((first, invitation, content)) = open else {
        return Err(why);
    };
    let new = NewKeys::draw().map_err(Error::Cryptography)?;
    let user = new.user();
    let public = new.public.clone();
    let make = || {
        let (mut own, signing) = new.into_content(first)?;
        own.invitation_receiving = Some(content.receiving);
        let key_slot = KeySlotKey::derive(salt_of(id), name, password, cost)?.seal(&own)?;
        let record = PeopleRecord {
            signer: people_records::public_key(&content.signing),
            knew: [invitation].into(),
            change: PeopleChange::Accepted {
                invitation,
                user,
                keys: public,
                key_slot: KeySlotHash(sha256(&key_slot)),
                proof: signing.sign(SignedKind::Acceptance, &invitation.0)?.to_vec(),
                own_entries: [].into(),
            },
        };
        let record = people_records::signed(&record, &content.signing)?;
        Ok((key_slot, record, signing))
    };
    let (key_slot, record, signing) = make().map_err(Error::Cryptography)?;
    Ok(CameIn {
        holder: SlotHolder {
            user,
            first_people_record: first,
            signing: Arc::new(signing),
        },
        key_slot,
        record,
    })
}

/// Why a name and a code that make one of `locators` open no slot of the document `id`.
fn why_no_slot(id: DocumentId, kept: &KeptPeople, locators: &[[u8; 32]]) -> Error {
    let peoples = people_records::who_invited_with(id.creating_step(), &kept.records, locators);
    let mut states = peoples
        .iter()
        .flat_map(|people| locators.iter().filter_map(|locator| people.code(locator)));
    refusal(states.next())
}

/// Why a code that is not open lets nobody in.
fn refusal(state: Option<CodeState>) -> Error {
    match state {
        Some(CodeState::Used) => Error::CodeUsed,
        Some(CodeState::Replaced) => Error::CodeReplaced,
        // One that is open and has no slot here: its slot is still to come.
        Some(CodeState::Open(_)) | None => Error::CodeWrong,
    }
}

/// What `who` is called by `people`.
fn name_of(who: &SlotHolder, people: &KeptPeople) -> String {
    let people = people_records::people_of(who.first_people_record, &people.records);
    let name = people.and_then(|people| people.user(who.user).map(|user| user.name.clone()));
    name.unwrap_or_default()
}

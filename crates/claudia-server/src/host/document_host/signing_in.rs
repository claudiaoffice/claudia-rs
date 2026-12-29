//! The document host's core, as somebody signs in (D3188, D3206): from then on until it ends, what this device makes in the
//! document is theirs. Before, the document is locked: it is stored and passed on, and nothing is made.

use std::sync::Arc;

use claudia_core::people::{InvitationState, People, Role, User, WhyOut};
use claudia_core::replication::{AuthorId, Branch, Dot};
use claudia_core::storage::{PeopleRecordId, Store};
use claudia_encrypt::SigningKeyPair;

use super::sessions::{LiveText, Sessions};
use super::who_writes::Counts;
use super::{DocumentHost, HostNow, HostOutput, HostParts, ShownTextChange};
use crate::Error;
use crate::error::UserName;
use crate::host::PeopleBytes;
use crate::program::AuthorPlace;

/// Somebody whose name and password opened a key slot: who they are, by what it holds.
#[derive(Debug, Clone)]
pub struct SlotHolder {
    /// Their author id.
    pub user: AuthorId,
    /// The document's first people record.
    pub first_people_record: PeopleRecordId,
    /// What they sign people records with, kept in memory while they are signed in: an owner's device confirms with it who
    /// came in (D3195).
    pub signing: Arc<SigningKeyPair>,
}

impl PartialEq for SlotHolder {
    /// Whether both are the same user of the same document: an id is made from the key.
    fn eq(&self, other: &Self) -> bool {
        (self.user, self.first_people_record) == (other.user, other.first_people_record)
    }
}

impl Eq for SlotHolder {}

/// Somebody on the list of the Share window.
#[derive(Clone, PartialEq, Eq)]
pub struct ListedPerson {
    /// What they are called.
    pub name: String,
    /// What they may do.
    pub role: Role,
    /// How their invitation stands; `None` for a user.
    pub invited: Option<InvitationState>,
    /// Whether somebody else used this user's code after them, and was not let in.
    pub code_tried_again: bool,
}

impl std::fmt::Debug for ListedPerson {
    /// Leaves the name out, so that it reaches no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListedPerson")
            .field("role", &self.role)
            .field("invited", &self.invited)
            .field("code_tried_again", &self.code_tried_again)
            .finish_non_exhaustive()
    }
}

/// Who `user` is by `people`: a user, or somebody who came in with a code and is out.
fn known(people: &People, user: AuthorId) -> Option<&User> {
    people.user(user).or_else(|| people.out(user).map(|(user, _)| user))
}

/// Who signed in on this device, and what the document host does for them alone.
#[derive(Debug)]
pub(super) struct SignedIn {
    /// Their author id.
    pub(super) user: AuthorId,
    /// The people of the document, them among it.
    pub(super) people: People,
    /// What they sign people records with; `None` in tests of what somebody signed in does.
    pub(super) signing: Option<Arc<SigningKeyPair>>,
    /// Their lock sessions in the document's text (Taiga #1044).
    pub(super) sessions: Sessions,
    /// Where they work, as the document's folder keeps it (Taiga #1063).
    pub(super) place: AuthorPlace,
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Signs `who` in at `now`, if nobody is yet, and returns what that made: see [`unlock`](Self::unlock).
    ///
    /// # Errors
    ///
    /// [`Error::SignedInAsAnother`] when somebody else is signed in; [`Error::WrongNameOrPassword`] when the document's
    /// people records don't make them a user of it; otherwise as [`unlock`](Self::unlock).
    pub fn sign_in(&mut self, who: SlotHolder, now: HostNow) -> Result<HostOutput, Error> {
        if let Some(signed_in) = &self.signed_in {
            return if signed_in.user == who.user {
                Ok(HostOutput::default())
            } else {
                Err(Error::SignedInAsAnother(UserName(self.user_name().to_owned())))
            };
        }
        let people = self.people_since(who.first_people_record)?;
        let people = people.filter(|people| self.is_founded_as(people));
        self.unlock_for(
            who.user,
            people.ok_or(Error::WrongNameOrPassword)?,
            Some(who.signing),
            now,
        )
    }

    /// Whether who is signed in is out of the document (D3195) and `who` is somebody else who is not: this document host then ends, for a
    /// new one that is `who`'s, as an opening belongs to one user (D3196).
    #[must_use]
    pub fn makes_way_for(&self, who: &SlotHolder) -> bool {
        let is_out = |people: &People| people.out(who.user).is_some();
        self.user() != Some(who.user) && self.why_out().is_some() && !self.people().is_some_and(is_out)
    }

    /// Takes in `people`, the first people records and key slots of a new document, and signs `founder` in to it at `now`, before
    /// its creating step is made, which is theirs.
    ///
    /// # Errors
    ///
    /// When the store fails, or as [`unlock`](Self::unlock).
    pub(crate) fn found(
        &mut self,
        founder: SlotHolder,
        people: PeopleBytes,
        now: HostNow,
    ) -> Result<HostOutput, Error> {
        // Within the limits, and nobody is connected to be sent them.
        let _ = self.take_people(None, people, now);
        if self.store_failed() {
            return Err(Error::StoreFailed);
        }
        let people = self.people_since(founder.first_people_record)?;
        let people = people.ok_or(Error::WrongNameOrPassword)?;
        self.unlock_for(founder.user, people, Some(founder.signing), now)
    }

    /// Unlocks the document for `user`, one of `people`: this opening is theirs from now on. What their openings that
    /// crashed left is recovered (D3095); they go on where they worked, a meeting with other devices that came while the
    /// document was locked decided now. Returns what that made.
    ///
    /// # Errors
    ///
    /// [`Error::WrongNameOrPassword`] when they are none of `people`; or when what the document's folder keeps for them cannot
    /// be read or written. The document then stays locked.
    pub fn unlock(&mut self, user: AuthorId, people: People, now: HostNow) -> Result<HostOutput, Error> {
        self.unlock_for(user, people, None, now)
    }

    /// As [`unlock`](Self::unlock), for `user` who signs with `signing`. Somebody who came in with a code and is out signs in
    /// too: they are told why, and can copy their text (D3195).
    ///
    /// What came while the document was locked is judged before anything else is done with it, by who counts once an owner said
    /// who came in.
    fn unlock_for(
        &mut self,
        user: AuthorId,
        people: People,
        signing: Option<Arc<SigningKeyPair>>,
        now: HostNow,
    ) -> Result<HostOutput, Error> {
        if known(&people, user).is_none() {
            return Err(Error::WrongNameOrPassword);
        }
        self.folder.signed_in(user)?;
        self.replica
            .use_session_of(user)
            .map_err(|error| Error::Document(Box::new(error)))?;
        let place = self.fit_place_to_the_file(user)?;
        self.signed_in = Some(SignedIn {
            user,
            people,
            signing,
            sessions: Sessions::new(user, claudia_composes::body_key(), self.radius),
            place: AuthorPlace::default(),
        });
        let mut output = HostOutput {
            connections: self.answer_the_people(),
            ..HostOutput::default()
        };
        self.replica.judge_again(&Counts::of(self.signed_in.as_ref()));
        output.extend(self.recover(now));
        output.extend(self.resume_place(place, now));
        self.settle_what_was_met(&mut output, now);
        self.go_on_alone(&mut output, now);
        self.meet_who_is_connected(now, &mut output);
        if self.connected() {
            output.connections.extend(self.send_own_acknowledgement(now));
        }
        self.keep_last_entries();
        Ok(self.finish(output, now, ShownTextChange::OnlyByWhatIsMade))
    }

    /// The people the records here make, when `first` is the document's first one; `None` when it is not here.
    pub(super) fn people_since(&mut self, first: PeopleRecordId) -> Result<Option<People>, Error> {
        let kept = self.replica.store().people();
        let kept = kept.map_err(|error| Error::Document(Box::new(error)))?;
        self.checked_records.take_in(&kept.records);
        Ok(self.checked_records.people(first))
    }

    /// Whether who `people` say founded the document made its creating step. Anybody could add another first record, and a slot
    /// for it: they would be the owner by it (D3205).
    fn is_founded_as(&self, people: &People) -> bool {
        let history = self.replica.history();
        let creating = history.creating_step();
        let step = history.steps().iter().find(|step| Some(step.id) == creating);
        creating == Some(people.document()) && step.is_some_and(|step| step.author == people.founder())
    }

    /// The author id of who is signed in; `None` while the document is locked.
    #[must_use]
    pub fn user(&self) -> Option<AuthorId> {
        self.signed_in.as_ref().map(|signed_in| signed_in.user)
    }

    /// The name of who is signed in, as the document's people records have it; empty while it is locked. Never log it.
    pub(super) fn user_name(&self) -> &str {
        self.user().and_then(|user| self.name_of(user)).unwrap_or_default()
    }

    /// What `author` is called, if they are a user of the document, also when they are away (D3197).
    pub(super) fn name_of(&self, author: AuthorId) -> Option<&str> {
        let user = known(&self.signed_in.as_ref()?.people, author)?;
        Some(user.name.as_str())
    }

    /// Who is signed in, as the people records have them, also when they are out; `None` while the document is locked.
    pub(super) fn own(&self) -> Option<&User> {
        let signed_in = self.signed_in.as_ref()?;
        known(&signed_in.people, signed_in.user)
    }

    /// Why who is signed in is no user of the document any more (D3195); `None` when they are, or nobody is signed in.
    #[must_use]
    pub fn why_out(&self) -> Option<WhyOut> {
        let signed_in = self.signed_in.as_ref()?;
        signed_in.people.out(signed_in.user).map(|(_, why)| why)
    }

    /// Whether who is signed in may only look, so that their windows get no history either.
    #[must_use]
    pub fn only_looks(&self) -> bool {
        self.own().is_some_and(|user| user.role == Role::Viewer)
    }

    /// Whether who is signed in may type: not who may only look, nor who is out.
    pub(super) fn may_type(&self) -> bool {
        self.why_out().is_none() && !self.only_looks()
    }

    /// Whether what who is signed in releases counts on every device: a claim somebody else left is let go only then.
    pub(super) fn counts_everywhere(&self) -> bool {
        self.may_type() && self.own().is_some_and(|user| user.confirmed)
    }

    /// The people of the document; `None` while it is locked.
    #[must_use]
    pub fn people(&self) -> Option<&People> {
        self.signed_in.as_ref().map(|signed_in| &signed_in.people)
    }

    /// Who is on the document's list for the Share window: its users, the first owner before the others, then who is invited;
    /// none while it is locked. Never log it.
    #[must_use]
    pub fn listed_people(&self) -> Vec<ListedPerson> {
        let Some(people) = self.people() else {
            return Vec::new();
        };
        let users = people
            .users()
            .filter(|(_, user)| user.confirmed)
            .map(|(_, user)| ListedPerson {
                name: user.name.clone(),
                role: user.role,
                invited: None,
                code_tried_again: people.code_tried_again(&user.name),
            });
        let invited = people.invited().iter().map(|person| ListedPerson {
            name: person.name.clone(),
            role: person.role,
            invited: Some(person.state),
            code_tried_again: false,
        });
        users.chain(invited).collect()
    }

    /// The branch who is signed in types on; main while the document is locked.
    pub(super) fn branch(&self) -> &Branch {
        self.signed_in
            .as_ref()
            .map_or(&Branch::Main, |signed_in| signed_in.sessions.branch())
    }

    /// Where who is signed in works; `None` while the document is locked.
    pub(super) fn place(&self) -> Option<&AuthorPlace> {
        self.signed_in.as_ref().map(|signed_in| &signed_in.place)
    }

    /// The text of the live lock session, if there is one.
    pub(super) fn live_text(&self) -> Option<LiveText> {
        self.signed_in.as_ref()?.sessions.live_text()
    }

    /// The claim of the live lock session, if there is one and it claimed something.
    pub(super) fn live_claim(&self) -> Option<Dot> {
        self.signed_in.as_ref()?.sessions.live_claim()
    }

    /// The sessions, and the parts of the document host they act on; `None` while the document is locked.
    pub(super) fn parts(&mut self) -> Option<(&mut Sessions, HostParts<'_, S>)> {
        let parts = HostParts {
            replica: &mut self.replica,
            windows: &self.windows,
            write_failed: &mut self.write_failed,
        };
        Some((&mut self.signed_in.as_mut()?.sessions, parts))
    }
}

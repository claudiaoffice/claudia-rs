//! The document host's core, as somebody signs in (D3188, D3206): from then on until it ends, what this device makes in the
//! document is theirs. Before, the document is locked: it is stored and passed on, and nothing is made.

use claudia_core::people::{People, Role};
use claudia_core::replication::{AuthorId, Branch, Dot};
use claudia_core::storage::{PeopleRecordId, Store};

use super::sessions::{LiveText, Sessions};
use super::{DocumentHost, HostNow, HostOutput, HostParts, ShownTextChange};
use crate::Error;
use crate::error::UserName;
use crate::host::PeopleBytes;
use crate::program::AuthorPlace;

/// Somebody whose name and password opened a key slot: who they are, by what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotHolder {
    /// Their author id.
    pub user: AuthorId,
    /// The document's first people record.
    pub first_people_record: PeopleRecordId,
}

/// Who signed in on this device, and what the document host does for them alone.
#[derive(Debug)]
pub(super) struct SignedIn {
    /// Their author id.
    pub(super) user: AuthorId,
    /// The people of the document, them among it.
    pub(super) people: People,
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
        self.unlock(who.user, people.ok_or(Error::WrongNameOrPassword)?, now)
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
        let _ = self.take_people(None, people);
        if self.store_failed() {
            return Err(Error::StoreFailed);
        }
        let people = self.people_since(founder.first_people_record)?;
        self.unlock(founder.user, people.ok_or(Error::WrongNameOrPassword)?, now)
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
        if people.user(user).is_none() {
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
            sessions: Sessions::new(user, claudia_composes::body_key(), self.radius),
            place: AuthorPlace::default(),
        });
        let mut output = self.recover(now);
        output.extend(self.resume_place(place, now));
        self.settle_what_was_met(&mut output, now);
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
        let user = self.signed_in.as_ref()?.people.user(author)?;
        Some(user.name.as_str())
    }

    /// The people of the document; `None` while it is locked.
    #[must_use]
    pub fn people(&self) -> Option<&People> {
        self.signed_in.as_ref().map(|signed_in| &signed_in.people)
    }

    /// What each user of the document is called and may do, the first owner before the others; none while it is locked. Never log it.
    #[must_use]
    pub fn users(&self) -> Vec<(String, Role)> {
        let users = self.people().into_iter().flat_map(People::users);
        users.map(|(_, user)| (user.name.clone(), user.role)).collect()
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

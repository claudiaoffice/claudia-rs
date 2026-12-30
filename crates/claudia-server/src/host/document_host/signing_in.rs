//! The document host's core, as somebody signs in (D3188, D3206): from then on until it ends, what this device makes in the
//! document is theirs, in an opening of its own. Before, the document is locked: it is kept and passed on unread, and nothing is
//! made.

use std::sync::Arc;

use claudia_core::people::{InvitationState, People, Role, User, WhyOut, Writers};
use claudia_core::replication::{AuthorId, Branch, Dot, Replica};
use claudia_core::storage::{PeopleRecordId, Store};
use claudia_encrypt::SigningKeyPair;

use super::document::Document;
use super::openings::Reading;
use super::sessions::{LiveText, Sessions};
use super::unjudged::Meetings;
use super::{DocumentHost, HostNow, HostOutput, HostParts, ShownTextChange};
use crate::Error;
use crate::error::UserName;
use crate::host::PeopleBytes;
use crate::program::AuthorPlace;
use crate::sealed::{DocumentBytes, EpochsNow, OwnKeys, PeoplePart};

/// Somebody whose name and password opened a key slot: who they are, by what it holds.
#[derive(Debug, Clone)]
pub struct SlotHolder {
    /// The document, by its creating step.
    pub document: Dot,
    /// Their author id.
    pub user: AuthorId,
    /// The document's first people record.
    pub first_people_record: PeopleRecordId,
    /// What they sign people records with, kept in memory while they are signed in: an owner's device confirms with it who
    /// came in (D3195).
    pub signing: Arc<SigningKeyPair>,
    /// What opens the document's keys for them.
    pub own: Arc<OwnKeys>,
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

/// The unlocked document: who signed in on this device, the replica that reads it for them, and what the document host does for
/// them alone.
#[derive(Debug)]
pub(super) struct SignedIn<S> {
    /// The replica, opened as they signed in, in which the keeper is meanwhile.
    pub(super) replica: Replica<S>,
    /// Their author id.
    pub(super) user: AuthorId,
    /// The people of the document, them among it.
    pub(super) people: People,
    /// What they sign people records with; `None` in tests of what somebody signed in does.
    pub(super) signing: Option<Arc<SigningKeyPair>>,
    /// The people part of the document as their keys open it; `None` in the same tests.
    pub(super) part: Option<PeoplePart>,
    /// The epochs by that.
    pub(super) epochs: Option<EpochsNow>,
    /// Their lock sessions in the document's text (Taiga #1044).
    pub(super) sessions: Sessions,
    /// Where they work, as the document's folder keeps it (Taiga #1063).
    pub(super) place: AuthorPlace,
    /// Their opening and who opened what, of a sealed document.
    pub(super) reading: Option<Reading>,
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
        if let Some(user) = self.user() {
            return if user == who.user {
                Ok(HostOutput::default())
            } else {
                Err(Error::SignedInAsAnother(UserName(self.user_name().to_owned())))
            };
        }
        self.unlock_with_keys(who, is_founded_as, now)
    }

    /// Whether who is signed in is out of the document (D3195) and `who` is somebody else who is not: the document is then
    /// [locked](Self::lock), and unlocked for them, as an opening belongs to one user (D3196).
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
        self.unlock_with_keys(founder, |_, _| true, now)
    }

    /// Unlocks the document for `who`, by the people part as their keys open it.
    fn unlock_with_keys(
        &mut self,
        who: SlotHolder,
        is_theirs: impl FnOnce(&Replica<S>, &People) -> bool,
        now: HostNow,
    ) -> Result<HostOutput, Error> {
        let kept = self.store().people();
        let kept = kept.map_err(|error| Error::Document(Box::new(error)))?;
        let mut part = PeoplePart::new(DocumentBytes::of(who.document), who.own);
        part.take_in(&kept);
        let people = part.people(who.first_people_record).ok_or(Error::WrongNameOrPassword)?;
        if part.needs_a_newer_version(&people) {
            return Err(Error::MadeByNewerVersion);
        }
        self.unlock_for(who.user, people, Some((who.signing, part)), is_theirs, now)
    }

    /// Unlocks the document for `user`, one of `people`: it is read, in an opening that is theirs. What their openings that
    /// crashed left is recovered (D3095); they go on where they worked, a meeting with other devices that came while the
    /// document was locked decided now. Returns what that made.
    ///
    /// # Errors
    ///
    /// [`Error::WrongNameOrPassword`] when they are none of `people`; or when what the document's folder keeps for them cannot
    /// be read or written, or the document can't be read. The document then stays locked, and goes on being kept.
    pub fn unlock(&mut self, user: AuthorId, people: People, now: HostNow) -> Result<HostOutput, Error> {
        self.unlock_for(user, people, None, |_, _| true, now)
    }

    /// As [`unlock`](Self::unlock), for `user`, who signs with the first of `keys` and reads the people part as the second says, if `is_theirs` says of the document as it is read that
    /// `people` are its people. Somebody who came in with a code and is out signs in too: they are told why, and can copy their text
    /// (D3195).
    ///
    /// What came while the document was locked is judged before anything else is done with it, by who counts once an owner said
    /// who came in.
    fn unlock_for(
        &mut self,
        user: AuthorId,
        people: People,
        keys: Option<(Arc<SigningKeyPair>, PeoplePart)>,
        is_theirs: impl FnOnce(&Replica<S>, &People) -> bool,
        now: HostNow,
    ) -> Result<HostOutput, Error> {
        if known(&people, user).is_none() {
            return Err(Error::WrongNameOrPassword);
        }
        self.read_for(user, people, keys)?;
        let place = self.begin_opening_of(user, is_theirs).inspect_err(|_| self.unread())?;
        if let Some(sealing) = &mut self.sealing {
            sealing.creating_began();
        }
        self.follow_the_cover();
        self.forget_unnamed_lines();
        self.read_places();
        if self.not_delivered() > 0 {
            self.asking.begin(now);
        }
        self.ask_for_lacking_lines(now);
        let mut connections = self.no_new_openings();
        connections.extend(self.answer_the_people(true, now));
        let mut output = HostOutput {
            connections,
            ..HostOutput::default()
        };
        self.judge_again();
        self.judge_what_came_while_locked();
        self.recovers_later = true;
        output.extend(self.recover_if_it_waited(now));
        output.extend(self.resume_place(place, now));
        self.settle_what_was_met(&mut output, now);
        self.go_on_alone(&mut output, now);
        self.meet_who_is_connected(now, &mut output);
        self.drop_what_never_counts(None, &mut PeopleBytes::default());
        self.keep_last_entries();
        Ok(self.finish(output, now, ShownTextChange::OnlyByWhatIsMade))
    }

    /// Reads the locked document for `user`, one of `people`, who has `keys`, in an opening not begun yet: nothing is written.
    ///
    /// # Errors
    ///
    /// When it can't be read: it then stays locked. [`Error::SignedInAsAnother`] when it is not locked.
    fn read_for(
        &mut self,
        user: AuthorId,
        people: People,
        keys: Option<(Arc<SigningKeyPair>, PeoplePart)>,
    ) -> Result<(), Error> {
        if self.user().is_some() {
            return Err(Error::SignedInAsAnother(UserName(self.user_name().to_owned())));
        }
        let (signing, part) = keys.unzip();
        let epochs = part.as_ref().and_then(|part| EpochsNow::of(part, &people, user));
        let reading = match &self.sealing {
            None => None,
            Some(sealing) => {
                let records = self.document.keeper().openings();
                let records = records.map_err(|error| Error::Document(Box::new(error)))?;
                // Whoever signs in has the key they sign with.
                let (Some(signing), Some(part), Some(epochs)) = (&signing, &part, &epochs) else {
                    return Err(Error::WrongNameOrPassword);
                };
                let mut reading =
                    Reading::begin(sealing, Arc::clone(signing), part.own().secret.clone(), user, &people)?;
                epochs.hang_on(part, reading.keyring());
                reading.judge(records, &people, &part.read().records);
                Some(reading)
            }
        };
        let opening = match &reading {
            None => self.folder.next_opening()?,
            Some(reading) => self.folder.next_opening_is(reading.opening()),
        };
        let seals = reading.as_ref().map(Reading::seals);
        let keeper = self.document.take().into_keeper();
        let read = Replica::unlock_sealed(opening, keeper, seals, &Writers::new(&people, Some(user)));
        let mut replica = match read {
            Ok(replica) => replica,
            Err(not_unlocked) => {
                self.document = Document::Locked(Box::new(not_unlocked.keeper));
                return Err(Error::Document(Box::new(not_unlocked.error)));
            }
        };
        replica.set_lock_times(self.lock_times);
        self.document = Document::Unlocked(Box::new(SignedIn {
            replica,
            user,
            people,
            signing,
            part,
            epochs,
            sessions: Sessions::new(user, claudia_composes::body_key(), self.radius),
            place: AuthorPlace::default(),
            reading,
        }));
        Ok(())
    }

    /// Begins the opening of `user`, for whom the document was read, if `is_theirs`: it is on the list before anything is made in it
    /// (D3090). Returns where they work.
    fn begin_opening_of(
        &mut self,
        user: AuthorId,
        is_theirs: impl FnOnce(&Replica<S>, &People) -> bool,
    ) -> Result<AuthorPlace, Error> {
        let signed_in = self.signed_in();
        if !signed_in.is_some_and(|signed_in| is_theirs(&signed_in.replica, &signed_in.people)) {
            // Somebody changed the first step in the file, and no other device sent it again yet: their password is right (D3274).
            let has_begun = self.main().is_some();
            return Err(if has_begun {
                Error::WrongNameOrPassword
            } else {
                Error::UnfinishedDocument
            });
        }
        self.folder.signed_in(user)?;
        self.replica_mut()
            .map_or(Ok(()), |replica| replica.use_session_of(user))
            .map_err(|error| Error::Document(Box::new(error)))?;
        self.fit_place_to_the_file(user)
    }

    /// The document was read and nobody could sign in: it is locked again, and the opening made nothing.
    fn unread(&mut self) {
        self.document = Document::Locked(Box::new(self.document.take().into_keeper()));
        if self.folder.forget_this_opening().is_err() {
            tracing::warn!("the list of a document's openings could not be written");
        }
    }

    /// Judges what came while the document was locked as it would have been when it came (D3267): whom the device met wrote beside us,
    /// and which claims are to be let go.
    fn judge_what_came_while_locked(&mut self) {
        let delivered = self.replica().map_or(0, |replica| replica.history().steps().len());
        self.keep_who_also_wrote(delivered, Meetings::first_ones_while_locked());
        let mut met = self.met.clone();
        self.work_out_what_was_met(&mut met);
        if met != self.met {
            self.keep_met_or_close(met);
        }
        self.forget_meetings_judged();
    }

    /// The author id of who is signed in; `None` while the document is locked.
    #[must_use]
    pub fn user(&self) -> Option<AuthorId> {
        self.signed_in().map(|signed_in| signed_in.user)
    }

    /// The name of who is signed in, as the document's people records have it; empty while it is locked. Never log it.
    pub(super) fn user_name(&self) -> &str {
        self.user().and_then(|user| self.name_of(user)).unwrap_or_default()
    }

    /// What `author` is called, if they are a user of the document, also when they are away (D3197).
    pub(super) fn name_of(&self, author: AuthorId) -> Option<&str> {
        let user = known(&self.signed_in()?.people, author)?;
        Some(user.name.as_str())
    }

    /// Who is signed in, as the people records have them, also when they are out; `None` while the document is locked.
    pub(super) fn own(&self) -> Option<&User> {
        let signed_in = self.signed_in()?;
        known(&signed_in.people, signed_in.user)
    }

    /// Why who is signed in is no user of the document any more (D3195); `None` when they are, or nobody is signed in.
    #[must_use]
    pub fn why_out(&self) -> Option<WhyOut> {
        let signed_in = self.signed_in()?;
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
        self.signed_in().map(|signed_in| &signed_in.people)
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
        self.signed_in()
            .map_or(&Branch::Main, |signed_in| signed_in.sessions.branch())
    }

    /// Where who is signed in works; `None` while the document is locked.
    pub(super) fn place(&self) -> Option<&AuthorPlace> {
        self.signed_in().map(|signed_in| &signed_in.place)
    }

    /// The text of the live lock session, if there is one.
    pub(super) fn live_text(&self) -> Option<LiveText> {
        self.signed_in()?.sessions.live_text()
    }

    /// The claim of the live lock session, if there is one and it claimed something.
    pub(super) fn live_claim(&self) -> Option<Dot> {
        self.signed_in()?.sessions.live_claim()
    }

    /// The sessions, and the parts of the document host they act on; `None` while the document is locked.
    pub(super) fn parts(&mut self) -> Option<(&mut Sessions, HostParts<'_, S>)> {
        let Document::Unlocked(signed_in) = &mut self.document else {
            return None;
        };
        let SignedIn { replica, sessions, .. } = &mut **signed_in;
        let parts = HostParts {
            replica,
            windows: &self.windows,
            write_failed: &mut self.write_failed,
        };
        Some((sessions, parts))
    }
}

/// Whether who `people` say founded the document in `replica` made its creating step. Anybody could add another first record, and a
/// slot for it: they would be the owner by it (D3205).
fn is_founded_as<S: Store>(replica: &Replica<S>, people: &People) -> bool {
    let history = replica.history();
    let creating = history.creating_step();
    let step = history.steps().iter().find(|step| Some(step.id) == creating);
    creating == Some(people.document()) && step.is_some_and(|step| step.author == people.founder())
}

//! A replica's lock sessions (D3028): begun with a claim, saved as the device's saved session, ended as one step and a
//! release, and recovered after a crash onto the branch they were on, in the next opening (D3074).

use super::{EndError, MakeError, Replica, SaveError};
use crate::replication::session::Start;
use crate::replication::{AuthorId, Branch, Dot, Key, LockEntry, OpeningId, Primitives, Rights, Session, Step};
use crate::storage::{
    NotSealed, OverLimit, SEALED_SESSION_FORMAT, SESSION_FORMAT, Store, UnsealError, after_format, seal_in, unseal_in,
};

impl<S: Store> Replica<S> {
    /// Begins a lock session of `author` on the visible characters `stretch` of the text `text` on `branch`, its cursor
    /// `cursor` characters into it (D3028): claims them, with the character before them, and saves the session as the
    /// device's saved session. On a branch not started yet nobody else can be, so the session claims nothing. Which
    /// stretch, such as n words on each side of the cursor, is the domain's.
    ///
    /// # Errors
    ///
    /// When someone else holds one of the characters; before the creating step is here ([`MakeError::NoDocument`]);
    /// when the branch has no heads here ([`MakeError::Unstarted`]), so that its result would come after nothing;
    /// when the store fails. Then no session begins; a claim made before the saved session failed is released by
    /// [`Replica::recover`], named with this opening.
    #[expect(
        clippy::too_many_arguments,
        reason = "who and when, on which branch, in which text, which stretch and where the cursor is"
    )]
    pub fn begin_session(
        &mut self,
        author: AuthorId,
        time: u64,
        branch: &Branch,
        text: Key,
        stretch: std::ops::Range<usize>,
        cursor: usize,
    ) -> Result<Session, MakeError<S::Error>> {
        self.begin(author, time, branch, text, (stretch, cursor), true)
    }

    /// Begins a lock session as [`Replica::begin_session`] does, but claims nothing, on any branch: the device is
    /// apart, which only the host knows, and its sessions on the offline branch claim nothing (D3120, D3077), also once the
    /// branch has started.
    ///
    /// # Errors
    ///
    /// [`MakeError::Unclaimed`] on main, where every session claims; otherwise as [`Replica::begin_session`], but for
    /// a held character, as nothing is claimed.
    #[expect(
        clippy::too_many_arguments,
        reason = "who and when, on which branch, in which text, which stretch and where the cursor is"
    )]
    pub fn begin_unclaimed_session(
        &mut self,
        author: AuthorId,
        time: u64,
        branch: &Branch,
        text: Key,
        stretch: std::ops::Range<usize>,
        cursor: usize,
    ) -> Result<Session, MakeError<S::Error>> {
        self.begin(author, time, branch, text, (stretch, cursor), false)
    }

    /// Begins a lock session on the visible characters of `held.0` of `text`, its cursor `held.1` characters into it,
    /// claiming them if `claims` and the branch has started.
    #[expect(
        clippy::too_many_arguments,
        reason = "as `begin_session`, and whether the session claims"
    )]
    fn begin(
        &mut self,
        author: AuthorId,
        time: u64,
        branch: &Branch,
        text: Key,
        (stretch, cursor): (std::ops::Range<usize>, usize),
        claims: bool,
    ) -> Result<Session, MakeError<S::Error>> {
        if self.replicated.history().creating_step().is_none() {
            return Err(MakeError::NoDocument);
        }
        let branch = &self.replicated.resolve(branch);
        if !claims && *branch == Branch::Main {
            return Err(MakeError::Unclaimed);
        }
        if self.replicated.branch(branch).heads().is_empty() {
            return Err(MakeError::Unstarted);
        }
        let empty = crate::replication::Sequence::default();
        let view = self.replicated.branch(branch);
        let sequence = view.content().text(&text).unwrap_or(&empty).clone();
        // What is past the end of the text is not there to hold.
        let length = sequence.text().chars().count();
        let stretch = stretch.start.min(length)..stretch.end.min(length);
        let claim = match branch {
            Branch::From(_) => None,
            _ if !claims => None,
            _ => Some(
                self.claim(author, time, branch, Session::holds(&sequence, stretch.clone()))?
                    .id,
            ),
        };
        let session = Session::begin(&Start {
            author,
            time,
            claim,
            branch: branch.clone(),
            key: text,
            text: &sequence,
            stretch,
            cursor,
            pause: self.replicated.lock_times().pause,
        });
        self.save_session(&session)?;
        Ok(session)
    }

    /// Saves `session` as the device's saved session, as it goes (D3035): after a crash, [`Replica::recover`]
    /// ends it. Where the document is sealed, it is too, for who is signed in alone.
    ///
    /// # Errors
    ///
    /// When it can't be sealed or the store fails; the saved session saved before stays.
    pub fn save_session(&mut self, session: &Session) -> Result<(), SaveError<S::Error>> {
        let mut bytes = seal_in(SESSION_FORMAT, session);
        if let Some(seals) = &self.seals {
            bytes = seals.unfinished(&bytes).map_err(SaveError::NotSealed)?;
            bytes.insert(0, SEALED_SESSION_FORMAT);
        }
        self.keeper.store_mut().save_session(&bytes).map_err(SaveError::Store)
    }

    /// The device's saved session, which `bytes` hold.
    fn read_session(&self, bytes: &[u8]) -> Result<Session, UnsealError> {
        let Some(seals) = &self.seals else {
            return unseal_in(SESSION_FORMAT, bytes);
        };
        let opened = seals.open_unfinished(after_format(SEALED_SESSION_FORMAT, bytes)?);
        unseal_in(SESSION_FORMAT, &opened.ok_or(UnsealError::Malformed)?)
    }

    /// The claim of the device's saved session, if there is one that has a claim and can be read: a program asks, before it recovers the
    /// session, whether it belongs to the document's file as it is now (D3227).
    #[must_use]
    pub fn claim_of_saved_session(&self) -> Option<Dot> {
        let saved = self.keeper.store().session().ok()??;
        self.read_session(&saved).ok()?.claim()
    }

    /// From now on the saved session is that of `author`, who signed in (D3188).
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub fn use_session_of(&mut self, author: AuthorId) -> Result<(), S::Error> {
        self.keeper.store_mut().use_session_of(author)
    }

    /// Forgets the device's saved session without ending it: it does not belong to the document's file (D3227).
    ///
    /// # Errors
    ///
    /// When the store fails; the saved session stays.
    pub fn forget_saved_session(&mut self) -> Result<(), S::Error> {
        self.keeper.store_mut().clear_session()
    }

    /// Ends `session` (D3028): makes its result, if it changed anything, as one step on its branch, after the branch's
    /// heads, then releases its claim, so that the release follows the result; then forgets the saved session. Returns
    /// the step made, to be sent with the release, and which dot each new character of the session became (D3120).
    /// The result is made even if the claim lost or expired meanwhile: it is pending wherever that matters, never lost
    /// (P2P design, decision 25). It names only what the branch holds (Taiga #1115): typing after a character whose
    /// step is hidden behind a claim since goes after the kept character before it, and a delete of one is left out.
    /// The saved session names the result's id before it is made, so that ending again
    /// after a failure or a crash makes it once. Should the branch have lost its heads since the session began, no
    /// step is made and nothing released: the session is not ended and stays saved, its result with it, for a later
    /// ending (`None`).
    ///
    /// # Errors
    ///
    /// When the store fails: what was stored before stays, and the saved session with it; [`EndError::NotFound`],
    /// not reached, when the result would name what its branch does not hold.
    pub fn end_session(
        &mut self,
        session: &mut Session,
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<Option<EndedSession>, EndError<S::Error>> {
        let Some(ended) = self.make_result_keeping_claim(session, time, rights)? else {
            return Ok(None);
        };
        if let Some(claim) = session.claim() {
            // A claim an owner released already needs no release.
            match self.release(session.author(), time, claim) {
                Err(MakeError::Store(error)) => return Err(EndError::Store(error)),
                Err(MakeError::NotSealed(error)) => return Err(EndError::NotSealed(error)),
                _ => {}
            }
        }
        self.keeper.store_mut().clear_session().map_err(EndError::Store)?;
        Ok(Some(ended))
    }

    /// Makes the result of `session` as [`Replica::end_session`] does, but keeps its claim and its saved session: the
    /// first half of a session hand-over at the longest time (D3120, D3076), which then begins the new session, claiming the same
    /// words before the old claim is released, so that others see no gap. Returns the result and the names, as
    /// [`Replica::end_session`] does; `None` when the branch lost its heads. A crash after it recovers the session
    /// without making the result again, and [`Replica::end_session`] after it only releases and forgets.
    ///
    /// # Errors
    ///
    /// As [`Replica::end_session`].
    pub fn make_result_keeping_claim(
        &mut self,
        session: &mut Session,
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<Option<EndedSession>, EndError<S::Error>> {
        let step = match self.made_before(session, &session.result()) {
            Some(made) => Some(made.clone()),
            None => match self.make_result(session, time, rights) {
                Ok(step) => step,
                Err(Unmade::Failed(error)) => return Err(error),
                Err(Unmade::Unended) => return Ok(None),
            },
        };
        let names = step.as_ref().map_or_else(Vec::new, |step| session.names(step.id));
        Ok(Some(EndedSession { step, names }))
    }

    /// Puts `session` on `branch`, its claim kept, and saves it so: a device that goes apart moves its live session
    /// onto its offline branch before it ends it, so that a crash in between recovers it there (D3120, the order that
    /// survives a kill; D3077). The session changes only once saved.
    ///
    /// # Errors
    ///
    /// As [`Replica::save_session`]; the session and the saved session stay as they were.
    pub fn move_session(&mut self, session: &mut Session, branch: Branch) -> Result<(), SaveError<S::Error>> {
        let mut moved = session.clone();
        moved.set_branch(branch);
        self.save_session(&moved)?;
        *session = moved;
        Ok(())
    }

    /// Makes the result of `session`, if it changes anything, as one step on its branch, after the branch's heads.
    /// First the session keeps only what its branch holds (Taiga #1115). It is saved so, with the result's id if there
    /// is a result, and taken in only once saved, so that a session saved and a live one never differ: an ending
    /// after a crash or a failure makes the same result, or none, even once a release showed what it left out.
    fn make_result(
        &mut self,
        session: &mut Session,
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<Option<Step<Primitives>>, Unmade<S::Error>> {
        let mut held = session.clone();
        self.replicated
            .keep_held(&mut held)
            .map_err(|id| Unmade::Failed(EndError::NotFound { id }))?;
        let result = held.result();
        if result.0.is_empty() {
            if held != *session {
                self.save_session(&held).map_err(|error| Unmade::Failed(error.into()))?;
                *session = held;
            }
            return Ok(None);
        }
        held.making(Some(self.replicated.history().next_id()));
        self.save_session(&held).map_err(|error| Unmade::Failed(error.into()))?;
        *session = held;
        match self.make_after(session.author(), time, session.branch(), &[], result, None, rights) {
            Ok(step) => Ok(Some(step.clone())),
            Err(error) => {
                // The id was not taken; another step may take it.
                session.making(None);
                match error {
                    MakeError::Store(error) => Err(Unmade::Failed(EndError::Store(error))),
                    // The session keeps only what its branch holds: were this reached, the invariant broke.
                    MakeError::NotFound { id } => Err(Unmade::Failed(EndError::NotFound { id })),
                    MakeError::Limit(over) => Err(Unmade::Failed(EndError::Limit(over))),
                    MakeError::NotSealed(error) => Err(Unmade::Failed(EndError::NotSealed(error))),
                    // The branch had heads when the session began, and a branch keeps them: this is not reached.
                    // Were it, the session stays saved, and its result with it, for a later ending.
                    MakeError::NoDocument
                    | MakeError::HasDocument
                    | MakeError::Unstarted
                    | MakeError::NotHeld
                    | MakeError::Unclaimed
                    | MakeError::Held { .. } => Err(Unmade::Unended),
                }
            }
        }
    }

    /// The result of `session` made by an ending that failed after it made it, as when the release or forgetting the
    /// saved session failed: delivered here, to be sent to the others, while the session is not ended yet. `None` when
    /// no such step is here.
    #[must_use]
    pub fn made_result(&self, session: &Session) -> Option<&Step<Primitives>> {
        self.made_before(session, &session.result())
    }

    /// The result of `session` made before an ending that failed or a crash: the step with the id its saved session
    /// names, if it is that result, and not another step that took the id after making the result failed.
    fn made_before(&self, session: &Session, result: &Primitives) -> Option<&Step<Primitives>> {
        let history = self.replicated.history();
        let made = &history.steps()[history.number_of(session.result_id()?)?];
        (made.author == session.author() && made.payload == *result).then_some(made)
    }

    /// Recovers from crashes (D3074): ends the session a crash left as the device's saved session, if any, onto the
    /// branch it was on, as [`Replica::end_session`] does, as a step of this opening; then releases every claim of the
    /// openings `openings` that has no release here, which no session ends any more: one handed over before a crash, or
    /// made before a saved session that could not be saved. The openings are those not closed cleanly, which the
    /// program keeps beside the store; this opening is released only if named. An opening whose store failed a write
    /// is not closed cleanly either: an entry whose write failed may be kept all the same, unknown to that
    /// opening, and the next opening reads it back and hands it out. A result made before, by an opening that crashed
    /// while it recovered, is not made again. Returns the step made and the releases made, to be sent to the others.
    ///
    /// # Errors
    ///
    /// When the store fails, or the saved session cannot be unsealed: then it stays, for a newer version to read, and
    /// an older format is told apart from a newer one ([`UnsealError::OlderFormat`]).
    /// What was made before the failure stays, and recovering again goes on from there; releases made before the
    /// failure are not returned then, and reach the others with the replica's lock entries ([`Replica::lock_entries`]).
    pub fn recover(
        &mut self,
        openings: &[OpeningId],
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<Recovered, RecoverError<S::Error>> {
        // The first lock entry this call makes; every one it makes comes after it.
        let mark = self.lock_mark();
        let step = match self.keeper.store().session().map_err(RecoverError::Store)? {
            Some(bytes) => {
                let mut session: Session = self.read_session(&bytes).map_err(RecoverError::Unseal)?;
                self.end_session(&mut session, time, rights)
                    .map_err(|error| match error {
                        EndError::Store(error) => RecoverError::Store(error),
                        EndError::NotFound { id } => RecoverError::NotFound { id },
                        EndError::Limit(over) => RecoverError::Limit(over),
                        EndError::NotSealed(error) => RecoverError::NotSealed(error),
                    })?
                    .and_then(|ended| ended.step)
            }
            None => None,
        };
        let left: Vec<_> = openings
            .iter()
            .flat_map(|&opening| self.replicated.locks().unreleased_of(opening))
            .collect();
        for (author, claim) in left {
            match self.release(author, time, claim) {
                Err(MakeError::Store(error)) => return Err(RecoverError::Store(error)),
                Err(MakeError::NotSealed(error)) => return Err(RecoverError::NotSealed(error)),
                _ => {}
            }
        }
        let releases = self.lock_entries_since(mark);
        Ok(Recovered { step, releases })
    }
}

/// Why [`Replica::end_session`] made no result.
enum Unmade<E> {
    /// The ending failed.
    Failed(EndError<E>),
    /// The session is not ended: it stays saved, its result with it, for a later ending.
    Unended,
}

/// What [`Replica::end_session`] made of a session it ended: its result, to be sent with the release, and which dot
/// each new character became, for the window that typed them (D3120).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndedSession {
    /// The session's result, if it changed anything: made now, or before by an ending that failed or a crash.
    pub step: Option<Step<Primitives>>,
    /// Each new character of the session left in the result, by its local number, with the dot it became, in the
    /// order they stand; empty without a step.
    pub names: Vec<(u64, Dot)>,
}

/// What [`Replica::recover`] made, to be sent to the others.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recovered {
    /// The result of the saved session, if it changed anything: made now, or before by an opening that crashed while
    /// it recovered.
    pub step: Option<Step<Primitives>>,
    /// The releases made, in the order made: of the saved session's claim, then of the claims of the openings named.
    pub releases: Vec<LockEntry>,
}

/// Why a session left by a crash could not be recovered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoverError<E> {
    /// The store failed.
    Store(E),
    /// The saved session could not be unsealed.
    Unseal(UnsealError),
    /// Its result would name what its branch does not hold ([`EndError::NotFound`]): not reached.
    NotFound {
        /// The first id named that is not there.
        id: Dot,
    },
    /// Its result would be over a limit of D3163 ([`EndError::Limit`]): the session stays saved, for a version that
    /// takes it.
    Limit(OverLimit),
    /// Its result or a release could not be sealed.
    NotSealed(NotSealed),
}

impl<E: std::fmt::Display> std::fmt::Display for RecoverError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Store(error) => write!(formatter, "the store failed: {error}"),
            Self::Unseal(UnsealError::NewerFormat { found }) => write!(
                formatter,
                "the saved session is in format {found}, newer than format {SESSION_FORMAT} that this version reads"
            ),
            Self::Unseal(UnsealError::OlderFormat { found }) => write!(
                formatter,
                "the saved session is in format {found}, older than format {SESSION_FORMAT} that this version reads"
            ),
            Self::Unseal(error) => write!(formatter, "the saved session could not be unsealed: {error}"),
            Self::NotSealed(error) => write!(formatter, "the saved session was not ended: {error}"),
            Self::NotFound { id } => write!(
                formatter,
                "the saved session's result names {id:?}, which is not in its branch"
            ),
            Self::Limit(over) => write!(formatter, "the saved session's result is not made: {over}"),
        }
    }
}

impl<E: std::error::Error> std::error::Error for RecoverError<E> {}

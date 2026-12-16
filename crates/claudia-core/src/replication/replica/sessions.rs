//! A replica's lock sessions (D3028): begun with a claim, saved as the device's draft, ended as one step and a
//! release, and recovered after a crash onto the branch they were on.

use super::{MakeError, Replica};
use crate::replication::session::Start;
use crate::replication::{AuthorId, Branch, Dot, Key, Primitives, Rights, Session, Step};
use crate::storage::{Store, seal, unseal};

impl<S: Store> Replica<S> {
    /// Begins a lock session of `author` on the visible characters `stretch` of the text `text` on `branch`, its cursor
    /// `cursor` characters into it (D3028): claims them, with the character before them, and saves the session as the
    /// device's draft. On a branch not started yet nobody else can be, so the session claims nothing. Which stretch,
    /// such as n words on each side of the cursor, is the domain's.
    ///
    /// # Errors
    ///
    /// When someone else holds one of the characters; when the store fails. Then no session begins.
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
        let empty = crate::replication::Sequence::default();
        let view = self.branches.view(branch, &self.history, &self.locks);
        let heads: Vec<Dot> = view.heads().iter().copied().collect();
        let sequence = view.content().text(&text).unwrap_or(&empty).clone();
        let claim = match branch {
            Branch::From(_) => None,
            _ => Some(
                self.claim(author, time, branch, Session::holds(&sequence, stretch.clone()))?
                    .id,
            ),
        };
        let session = Session::begin(&Start {
            author,
            time,
            claim,
            heads,
            key: text,
            text: &sequence,
            stretch,
            cursor,
            pause: self.lock_times.pause,
        });
        self.save_session(&session).map_err(MakeError::Store)?;
        Ok(session)
    }

    /// Saves `session` as the device's draft, as it goes (D3035): after a crash, [`Replica::recover_session`] ends it.
    ///
    /// # Errors
    ///
    /// When the store fails; the draft saved before stays.
    pub fn save_session(&mut self, session: &Session) -> Result<(), S::Error> {
        self.store.save_draft(&seal(session))
    }

    /// Ends `session` (D3028): makes its result, if it changed anything, as one step on its branch, after the branch's
    /// heads, then releases its claim, so that the release follows the result; then forgets the draft. The result is
    /// made even if the claim lost or expired meanwhile: it is pending wherever that matters, never lost (P2P design,
    /// decision 25). Returns the step made, if any, to be sent with the release.
    ///
    /// # Errors
    ///
    /// When the store fails: what was stored before stays, and the draft with it.
    pub fn end_session(
        &mut self,
        session: &Session,
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<Option<Step<Primitives>>, S::Error> {
        let branch = self.branch_of_session(session);
        let result = session.result();
        let step = if result.0.is_empty() {
            None
        } else {
            let step = self.make_after(session.author(), time, &branch, &[], result, None, rights)?;
            Some(step.clone())
        };
        if let Some(claim) = session.claim() {
            // A claim an owner released already needs no release.
            if let Err(MakeError::Store(error)) = self.release(session.author(), time, claim) {
                return Err(error);
            }
        }
        self.store.clear_draft()?;
        Ok(step)
    }

    /// Ends the session a crash left as the device's draft, if any, onto the branch it was on, as
    /// [`Replica::end_session`] does. Returns the step made, if any.
    ///
    /// # Errors
    ///
    /// When the store fails, or the draft cannot be unsealed (then it stays, for a newer version to read).
    pub fn recover_session(
        &mut self,
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<Option<Step<Primitives>>, RecoverError<S::Error>> {
        let Some(bytes) = self.store.draft().map_err(RecoverError::Store)? else {
            return Ok(None);
        };
        let session: Session = unseal(&bytes).map_err(RecoverError::Unseal)?;
        self.end_session(&session, time, rights).map_err(RecoverError::Store)
    }

    /// The branch `session` is on: its claim's, or, without a claim, the branch not started yet from its heads.
    fn branch_of_session(&self, session: &Session) -> Branch {
        session
            .claim()
            .and_then(|claim| self.locks.branch(claim).cloned())
            .unwrap_or_else(|| Branch::From(session.heads().iter().copied().collect()))
    }
}

/// Why a session left by a crash could not be recovered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoverError<E> {
    /// The store failed.
    Store(E),
    /// The draft could not be unsealed.
    Unseal(crate::storage::UnsealError),
}

impl<E: std::fmt::Display> std::fmt::Display for RecoverError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Store(error) => write!(formatter, "the store failed: {error}"),
            Self::Unseal(error) => write!(formatter, "the draft could not be unsealed: {error}"),
        }
    }
}

impl<E: std::error::Error> std::error::Error for RecoverError<E> {}

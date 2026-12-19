//! The branch the typing goes on (D3120, "Apart"; D3077): main, or while the device is apart its offline branch, where
//! sessions claim nothing; a live session is moved onto the offline branch before it ends.

use claudia_core::replication::{AuthorId, Branch, Key, MakeError, Primitives, Replica, Rights, Session, Step};
use claudia_core::storage::Store;

use super::{TextTyping, TypingEnding, TypingError, TypingFailure};

impl TextTyping {
    /// The device has gone apart (D3120): the live session, if any, is saved onto `offline` with its claim, then ended
    /// there, so that its result starts the offline branch and its claim is released on main; from then on sessions
    /// begin on `offline` and claim nothing. `offline` is `Branch::From` the heads of main and of the device's own
    /// pending steps, or the branch the author is kept on. An ending that failed before is finished first, on the
    /// branch it was on. Storing that the device is apart, before this, is the host's (step 1 of D3120's order).
    ///
    /// # Errors
    ///
    /// When the store fails, with the typing as it was if the session could not be moved, or as
    /// [`TextTyping::end_session`] fails, the typing then moved.
    pub fn go_apart<S: Store>(
        &mut self,
        replica: &mut Replica<S>,
        offline: Branch,
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<TypingEnding, Box<TypingError<S::Error>>> {
        let mark = replica.lock_mark();
        let ended = self.go_apart_from(replica, offline, time, rights);
        let locks = replica.lock_entries_since(mark);
        match ended {
            Ok(ended) => Ok(TypingEnding { ended, locks }),
            Err(mut error) => {
                error.locks = locks;
                Err(error)
            }
        }
    }

    /// Goes apart as [`TextTyping::go_apart`] does, the lock entries it makes left to the caller.
    fn go_apart_from<S: Store>(
        &mut self,
        replica: &mut Replica<S>,
        offline: Branch,
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<Option<claudia_core::replication::EndedSession>, Box<TypingError<S::Error>>> {
        let finished = if self.ending {
            self.end_live(replica, time, rights)?
        } else {
            None
        };
        if let Some(live) = self.live.as_mut() {
            replica.move_session(live, offline.clone()).map_err(|error| {
                Box::new(TypingError {
                    ended: None,
                    made: None,
                    locks: Vec::new(),
                    why: TypingFailure::Make(MakeError::Store(error)),
                })
            })?;
        }
        self.branch = offline;
        self.claims = false;
        let ended = self.end_live(replica, time, rights)?;
        Ok(ended.or(finished))
    }

    /// The device has met again, and types on `branch` with claims: the live session on the offline branch, if any,
    /// ends there first, so that its result does not land on the branch after a merge (D3120). Which branch, and
    /// merging, are the host's (Taiga #1063).
    ///
    /// # Errors
    ///
    /// As [`TextTyping::end_session`]: the typing then stays on the offline branch.
    pub fn come_back<S: Store>(
        &mut self,
        replica: &mut Replica<S>,
        branch: Branch,
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<TypingEnding, Box<TypingError<S::Error>>> {
        let ending = self.end_session(replica, time, rights)?;
        self.branch = branch;
        self.claims = true;
        Ok(ending)
    }

    /// Begins a session of `who` on `stretch` of `text`, its cursor `cursor` into it, on the typing's branch: claiming
    /// it, unless the device is apart (D3120).
    pub(super) fn begin<S: Store>(
        &self,
        replica: &mut Replica<S>,
        (author, time): (AuthorId, u64),
        text: Key,
        stretch: std::ops::Range<usize>,
        cursor: usize,
    ) -> Result<Session, MakeError<S::Error>> {
        if self.claims {
            replica.begin_session(author, time, &self.branch, text, stretch, cursor)
        } else {
            replica.begin_unclaimed_session(author, time, &self.branch, text, stretch, cursor)
        }
    }

    /// Takes in that `made` was made on the typing's branch: the first step made on a branch not started yet starts
    /// it, and the next ones go on the branch it named, never on a second branch from the same heads.
    pub(super) fn started(&mut self, made: Option<&Step<Primitives>>) {
        if let (Branch::From(_), Some(step)) = (&self.branch, made) {
            self.branch = Branch::Id(step.id);
        }
    }
}

//! Ctrl-Z in a live session (D3028; agreed on Taiga #1012): it undoes inside the session, saved as typing is, and ends
//! the session once nothing is left to undo inside it.

use claudia_core::replication::{MakeError, Primitives, Replica, Rights};
use claudia_core::storage::Store;

use super::{TextTyping, TypingEnding, TypingError, TypingFailure};

impl TextTyping {
    /// Undoes the last unit of the live session, a word or what was typed before a pause, and saves the session before
    /// it returns: `None`. With nothing left to undo inside it, or no session live, it ends the session instead, as
    /// [`TextTyping::end_session`] does, and returns what that made; the next Ctrl-Z undoes steps of the history, which
    /// is not the typing's.
    ///
    /// # Errors
    ///
    /// When the store fails, the session as it was before the undo; or as [`TextTyping::end_session`].
    pub fn undo<S: Store>(
        &mut self,
        replica: &mut Replica<S>,
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<Option<TypingEnding>, Box<TypingError<S::Error>>> {
        if let Some(live) = self.live.as_ref().filter(|_| !self.ending) {
            let mut undone = live.clone();
            if undone.undo() {
                replica.save_session(&undone).map_err(|error| {
                    Box::new(TypingError {
                        ended: None,
                        made: None,
                        locks: Vec::new(),
                        why: TypingFailure::Make(MakeError::Store(error)),
                    })
                })?;
                self.live = Some(undone);
                return Ok(None);
            }
        }
        self.end_session(replica, time, rights).map(Some)
    }
}

//! The session hand-over at the longest time (D3120, D3076): the session's result, then the new claim on the same
//! words around the caret, then the old release, so that others see no gap. #1088's tests repeat its kernel calls in
//! this order (`claudia-core/tests/claims_stored_first/device.rs`, `Device::hand_session_over`).

use claudia_core::replication::{
    AuthorId, Dot, EndedSession, Key, MakeError, Primitives, Replica, Rights, SessionChar,
};
use claudia_core::storage::Store;

use super::{TextTyping, TypingError, TypingFailure, TypingOutcome};

/// What a session hand-over keeps of the old session once its result is made.
struct Handing {
    author: AuthorId,
    time: u64,
    /// The text it was in.
    text: Key,
    /// The character its caret was after, named by its dot.
    caret: Option<Dot>,
    /// Its claim, released once the new session holds.
    claim: Option<Dot>,
}
use crate::TextAnchor;
use crate::session_stretch::session_stretch;

impl TextTyping {
    /// Hands the live session over at the longest time (D3120): makes its result while its claim still holds, begins a
    /// new session on the words around the caret, claiming them if the device is not apart, and only then releases
    /// the old claim. The window types on into the new session, named by the dots `ended` gives. When the new session
    /// cannot begin, as when another device's claim holds those words now, the old session ends as usual and none is
    /// live. With no session live, it changes nothing; an ending that failed before is finished instead.
    ///
    /// # Errors
    ///
    /// When the store fails or the session cannot be ended, as [`TextTyping::end_session`] does; when the store
    /// fails as the new session begins or the old claim is released, with the old session ended, and the new one
    /// live once begun.
    pub fn hand_session_over<S: Store>(
        &mut self,
        replica: &mut Replica<S>,
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<TypingOutcome, Box<TypingError<S::Error>>> {
        let mark = replica.lock_mark();
        let handed = self.hand(replica, time, rights);
        let locks = replica.lock_entries_since(mark);
        match handed {
            Ok(mut handed) => {
                handed.locks = locks;
                Ok(handed)
            }
            Err(mut error) => {
                error.locks = locks;
                Err(error)
            }
        }
    }

    /// Hands over as [`TextTyping::hand_session_over`] does, the lock entries it makes left to the caller.
    fn hand<S: Store>(
        &mut self,
        replica: &mut Replica<S>,
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<TypingOutcome, Box<TypingError<S::Error>>> {
        let ended_only = |ended| TypingOutcome {
            ended,
            step: None,
            caret: None,
            began: false,
            locks: Vec::new(),
        };
        let Some(old) = self.live.as_mut().filter(|_| !self.ending) else {
            return self.end_live(replica, time, rights).map(ended_only);
        };
        let (author, text, caret, claim) = (old.author(), old.text().clone(), old.caret(), old.claim());
        match replica.make_result_keeping_claim(old, time, rights) {
            Ok(Some(ended)) => {
                self.started(ended.step.as_ref());
                // The caret's local number, if any, is named now: the result names every new character it keeps.
                let caret = caret.map(|caret| super::dot_of(caret, &ended.names));
                let old = Handing {
                    author,
                    time,
                    text,
                    caret,
                    claim,
                };
                self.claim_again(replica, ended, old, rights)
            }
            unended => Err(self.ending_failed(replica, super::unended_why(unended.err()))),
        }
    }

    /// The rest of a session hand-over, once the result `ended` of `old` is made: the new session around the caret, then the
    /// release of the old claim; or, when the new session cannot begin, the old session ended as usual.
    fn claim_again<S: Store>(
        &mut self,
        replica: &mut Replica<S>,
        ended: EndedSession,
        old: Handing,
        rights: &impl Rights<Primitives>,
    ) -> Result<TypingOutcome, Box<TypingError<S::Error>>> {
        let Handing {
            author,
            time,
            text: key,
            caret,
            claim,
        } = old;
        let place = self.read(replica, &key, |text| {
            let characters: Vec<char> = text.text().chars().collect();
            let at = caret.map_or(TextAnchor::Start, TextAnchor::After).offset_in(text)?;
            let stretch = session_stretch(&characters, at..at, self.radius);
            let cursor = at - stretch.start;
            Some((stretch, cursor))
        });
        let begun = match place {
            Some((stretch, cursor)) => self.begin(replica, (author, time), key, stretch, cursor).map_err(Some),
            // The caret is hidden: the result is pending behind a claim that won over the old one (D3062).
            None => Err(None),
        };
        let new = match begun {
            Ok(new) => new,
            Err(why) => {
                // The old session ends as usual: its result is made already, so this only releases and forgets.
                self.end_live(replica, time, rights)?;
                let refused = TypingOutcome {
                    ended: Some(ended.clone()),
                    step: None,
                    caret: caret.map(SessionChar::Dot),
                    began: false,
                    locks: Vec::new(),
                };
                return match why {
                    Some(MakeError::Store(error)) => Err(Box::new(TypingError {
                        ended: Some(ended),
                        made: None,
                        locks: Vec::new(),
                        why: TypingFailure::Make(MakeError::Store(error)),
                    })),
                    _ => Ok(refused),
                };
            }
        };
        let new_caret = new.caret();
        self.live = Some(new);
        if let Some(claim) = claim
            && let Err(MakeError::Store(error)) = replica.release(author, time, claim)
        {
            // The new session is live and saved; recovery releases the old claim (D3074).
            return Err(Box::new(TypingError {
                ended: Some(ended),
                made: None,
                locks: Vec::new(),
                why: TypingFailure::Make(MakeError::Store(error)),
            }));
        }
        Ok(TypingOutcome {
            ended: Some(ended),
            step: None,
            caret: new_caret,
            began: true,
            locks: Vec::new(),
        })
    }
}

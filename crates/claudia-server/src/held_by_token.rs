//! Things held in memory for whoever has their token, no longer than somebody waits for them: what was read of files for
//! import (D3254), and exported files (D3256).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::oneshot;

use crate::Error;
use crate::program::random;

/// What is held, the oldest first.
pub(crate) struct HeldByToken<T> {
    at_most: usize,
    held: Mutex<VecDeque<Entry<T>>>,
}

struct Entry<T> {
    token: String,
    value: Arc<T>,
    /// Told when it is not held any more, with why.
    ended: oneshot::Sender<HoldEnd>,
}

/// Why something is not held any more though its [`Hold`] lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HoldEnd {
    /// It was used up.
    Used,
    /// Newer ones took its place.
    Replaced,
}

impl<T> std::fmt::Debug for HeldByToken<T> {
    /// Leaves out what is held and the tokens, so that neither a person's words nor what gives them out reach a log (coding
    /// standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HeldByToken").finish_non_exhaustive()
    }
}

/// Holds something for as long as this lives.
pub(crate) struct Hold<T> {
    token: String,
    held: Arc<HeldByToken<T>>,
    ended: oneshot::Receiver<HoldEnd>,
}

impl<T> Hold<T> {
    /// What names it. Never log it.
    pub(crate) fn token(&self) -> &str {
        &self.token
    }

    /// Completes once it is not held any more though this lives, with why.
    pub(crate) async fn ended(&mut self) -> HoldEnd {
        // The sender goes only as this is dropped, or after it said why.
        (&mut self.ended).await.unwrap_or(HoldEnd::Replaced)
    }
}

impl<T> Drop for Hold<T> {
    fn drop(&mut self) {
        self.held.take_out(&self.token);
    }
}

impl<T> HeldByToken<T> {
    /// Holds nothing yet, and never more than `at_most`.
    pub(crate) fn of_at_most(at_most: usize) -> Self {
        let held = Mutex::new(VecDeque::new());
        Self { at_most, held }
    }

    /// Holds `value` as long as what this returns lives. The oldest goes when there are too many.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers for its token.
    pub(crate) fn hold(self: &Arc<Self>, value: T) -> Result<Hold<T>, Error> {
        // Nobody can guess it, and one of before a restart names nothing.
        let token = format!("{:016x}{:016x}", random::draw()?, random::draw()?);
        let (ended, when_ended) = oneshot::channel();
        let entry = Entry {
            token: token.clone(),
            value: Arc::new(value),
            ended,
        };
        let replaced = {
            let mut held = self.held();
            held.push_back(entry);
            if held.len() > self.at_most {
                held.pop_front()
            } else {
                None
            }
        };
        if let Some(replaced) = replaced {
            // Whoever waited may be gone just now.
            let _ = replaced.ended.send(HoldEnd::Replaced);
        }
        Ok(Hold {
            token,
            held: Arc::clone(self),
            ended: when_ended,
        })
    }

    /// What `token` names, if it is held.
    pub(crate) fn find(&self, token: &str) -> Option<Arc<T>> {
        let held = self.held();
        let entry = held.iter().find(|entry| entry.token == token)?;
        Some(Arc::clone(&entry.value))
    }

    /// Holds what `token` names no more, and tells whoever waits `why`.
    pub(crate) fn end(&self, token: &str, why: HoldEnd) {
        if let Some(entry) = self.take_out(token) {
            let _ = entry.ended.send(why);
        }
    }

    fn take_out(&self, token: &str) -> Option<Entry<T>> {
        let mut held = self.held();
        let place = held.iter().position(|entry| entry.token == token)?;
        held.remove(place)
    }

    /// What is held, also after a thread panicked holding it: each change to it is whole.
    fn held(&self) -> MutexGuard<'_, VecDeque<Entry<T>>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many are held.
    #[cfg(test)]
    pub(crate) fn count(&self) -> usize {
        self.held().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_held_is_named_and_not_shown() {
        let store = Arc::new(HeldByToken::of_at_most(1));
        let held = store.hold("Dear Ben").unwrap();
        assert_eq!(store.find(held.token()).as_deref(), Some(&"Dear Ben"));
        assert_eq!(format!("{store:?}"), "HeldByToken { .. }");
    }
}

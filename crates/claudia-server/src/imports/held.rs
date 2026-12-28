//! What was read of files, until a document is made of it or nobody waits for it any more (D3254).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use claudia_core::replication::Primitives;
use claudia_protocol::imports::ImportEnd;
use tokio::sync::oneshot;

use crate::Error;
use crate::program::random;

/// What was read of files and is waited for, the oldest first.
#[derive(Debug)]
pub(crate) struct HeldImports {
    at_most: usize,
    held: Mutex<VecDeque<Entry>>,
}

struct Entry {
    token: String,
    start: Arc<HeldStart>,
    /// Told when it is not held any more, with why.
    ended: oneshot::Sender<ImportEnd>,
}

/// What a document made of a file starts with.
struct HeldStart {
    start: Primitives,
    /// Whether a document was made of it. Held locked while one is being made, so that two windows that name one file make
    /// one document, and the second has its chance if the first failed.
    used: tokio::sync::Mutex<bool>,
}

impl std::fmt::Debug for Entry {
    /// Leaves everything out, so that neither a person's words nor what gives them out reach a log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Entry").finish_non_exhaustive()
    }
}

/// Holds what was read of a file for as long as it lives: whoever waits for the document keeps it.
pub(crate) struct HeldImport {
    token: String,
    held: Arc<HeldImports>,
    ended: oneshot::Receiver<ImportEnd>,
}

impl HeldImport {
    /// What names it in the hello that makes the document.
    pub(crate) fn token(&self) -> &str {
        &self.token
    }

    /// Completes once it is not held any more though this lives, with why.
    pub(crate) async fn ended(&mut self) -> ImportEnd {
        // The sender goes only as this is dropped, or after it said why.
        (&mut self.ended).await.unwrap_or(ImportEnd::Replaced)
    }
}

impl Drop for HeldImport {
    fn drop(&mut self) {
        self.held.take_out(&self.token);
    }
}

impl HeldImports {
    /// Holds nothing yet, and never more than `at_most`.
    pub(super) fn of_at_most(at_most: usize) -> Self {
        Self {
            at_most,
            held: Mutex::default(),
        }
    }

    /// Holds `start`, what a document starts with, as long as what this returns lives. The oldest goes when there are too many.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers for its token.
    pub(crate) fn hold(self: &Arc<Self>, start: Primitives) -> Result<HeldImport, Error> {
        // Nobody can guess it, and one of before a restart names nothing.
        let token = format!("{:016x}{:016x}", random::draw()?, random::draw()?);
        let (ended, when_ended) = oneshot::channel();
        let entry = Entry {
            token: token.clone(),
            start: Arc::new(HeldStart {
                start,
                used: tokio::sync::Mutex::new(false),
            }),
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
            let _ = replaced.ended.send(ImportEnd::Replaced);
        }
        Ok(HeldImport {
            token,
            held: Arc::clone(self),
            ended: when_ended,
        })
    }

    /// Makes a document with `make` of what `token` names. It is used up only when that succeeds, so that a mistyped password
    /// costs no new reading of the file. One that is being made is finished also when nobody waits for it any more.
    ///
    /// # Errors
    ///
    /// [`Error::ImportGone`] when `token` names nothing, or a document was made of it; else what `make` fails with.
    pub(crate) async fn make<T>(
        &self,
        token: &str,
        make: impl AsyncFnOnce(Primitives) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let found = self
            .held()
            .iter()
            .find(|entry| entry.token == token)
            .map(|entry| Arc::clone(&entry.start));
        let held = found.ok_or(Error::ImportGone)?;
        let mut used = held.used.lock().await;
        if *used {
            return Err(Error::ImportGone);
        }
        let document = make(held.start.clone()).await?;
        *used = true;
        if let Some(entry) = self.take_out(token) {
            let _ = entry.ended.send(ImportEnd::Used);
        }
        Ok(document)
    }

    fn take_out(&self, token: &str) -> Option<Entry> {
        let mut held = self.held();
        let place = held.iter().position(|entry| entry.token == token)?;
        held.remove(place)
    }

    /// What is held, also after a thread panicked holding it: each change to it is whole.
    fn held(&self) -> MutexGuard<'_, VecDeque<Entry>> {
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

    /// Ana presses Import in two windows, or twice: one document is made. When the first fails, the second has its chance.
    #[tokio::test]
    async fn of_two_that_name_one_file_the_second_waits_for_the_first() {
        for first_succeeds in [true, false] {
            let imports = Arc::new(HeldImports::of_at_most(1));
            let mut held = imports.hold(Primitives::default()).unwrap();
            let token = held.token().to_owned();
            let (finish, finished) = oneshot::channel::<()>();
            let first = imports.make(&token, async |_| {
                finished.await.unwrap();
                if first_succeeds {
                    Ok("first")
                } else {
                    Err(Error::WeakPassword)
                }
            });
            let second = imports.make(&token, async |_| Ok("second"));
            let (first, second, ()) = tokio::join!(biased; first, second, async { finish.send(()).unwrap() });
            if first_succeeds {
                assert_eq!(first.unwrap(), "first");
                assert!(matches!(second, Err(Error::ImportGone)), "{second:?}");
            } else {
                assert!(matches!(first, Err(Error::WeakPassword)), "{first:?}");
                assert_eq!(second.unwrap(), "second");
            }
            assert_eq!(held.ended().await, ImportEnd::Used);
            assert_eq!(imports.count(), 0);
        }
    }

    /// Cancel comes too late once Import was pressed.
    #[tokio::test]
    async fn a_document_that_is_being_made_is_finished_though_the_page_goes() {
        let imports = Arc::new(HeldImports::of_at_most(1));
        let held = imports.hold(Primitives::default()).unwrap();
        let token = held.token().to_owned();
        let made = imports.make(&token, async |_| {
            drop(held);
            Ok(())
        });
        assert!(made.await.is_ok());
        assert_eq!(imports.count(), 0);
    }
}

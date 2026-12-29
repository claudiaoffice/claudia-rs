//! What was read of files, until a document is made of it or nobody waits for it any more (D3254).

use std::sync::Arc;

use claudia_core::replication::Primitives;

use crate::Error;
use crate::held_by_token::{HeldByToken, Hold, HoldEnd};

/// What was read of files and is waited for.
#[derive(Debug)]
pub(crate) struct HeldImports(Arc<HeldByToken<HeldStart>>);

/// What a document made of a file starts with.
pub(crate) struct HeldStart {
    start: Primitives,
    /// Whether a document was made of it. Held locked while one is being made, so that two windows that name one file make
    /// one document, and the second has its chance if the first failed.
    used: tokio::sync::Mutex<bool>,
}

/// Holds what was read of a file for as long as it lives: whoever waits for the document keeps it.
pub(crate) type HeldImport = Hold<HeldStart>;

impl HeldImports {
    /// Holds nothing yet, and never more than `at_most`.
    pub(super) fn of_at_most(at_most: usize) -> Self {
        Self(Arc::new(HeldByToken::of_at_most(at_most)))
    }

    /// Holds `start`, what a document starts with, as long as what this returns lives. The oldest goes when there are too many.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers for its token.
    pub(crate) fn hold(&self, start: Primitives) -> Result<HeldImport, Error> {
        let used = tokio::sync::Mutex::new(false);
        self.0.hold(HeldStart { start, used })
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
        let held = self.0.find(token).ok_or(Error::ImportGone)?;
        let mut used = held.used.lock().await;
        if *used {
            return Err(Error::ImportGone);
        }
        let document = make(held.start.clone()).await?;
        *used = true;
        self.0.end(token, HoldEnd::Used);
        Ok(document)
    }

    /// How many are held.
    #[cfg(test)]
    pub(crate) fn count(&self) -> usize {
        self.0.count()
    }
}

#[cfg(test)]
mod tests {
    use tokio::sync::oneshot;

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
            assert_eq!(held.ended().await, HoldEnd::Used);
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

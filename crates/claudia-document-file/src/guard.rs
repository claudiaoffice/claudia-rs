//! The guard that keeps a second store off a file this program has open (D3087): two would each cut off the other's
//! lines. Other programs are kept out by the working folder's lock (D3222). Not a lock on the file, which on Windows would
//! keep every other reader out, so the file could not be copied while it is open.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use crate::{Error, io_error};

/// The canonical paths of the files a store in this program has open.
static OPEN: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// That a store has the file open; dropping it frees the file.
#[derive(Debug)]
pub(crate) struct Guard(PathBuf);

impl Guard {
    /// Takes the file at `path`, which must exist, under its canonical path, so that two spellings of one file are one.
    ///
    /// # Errors
    ///
    /// When another store in this program has it open, and when its canonical path cannot be found.
    pub(crate) fn take(path: &Path) -> Result<Self, Error> {
        let canonical = std::fs::canonicalize(path).map_err(io_error(path))?;
        if !open().insert(canonical.clone()) {
            return Err(Error::AlreadyOpen { path: path.to_owned() });
        }
        Ok(Self(canonical))
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        open().remove(&self.0);
    }
}

/// The set, even if a thread panicked while holding it: each change to it is one call, which leaves it whole.
fn open() -> std::sync::MutexGuard<'static, BTreeSet<PathBuf>> {
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

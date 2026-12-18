//! The data folder (D3084): the settings and every document's folder, used by one program at a time.

use std::fs::{File, TryLockError};
use std::path::PathBuf;

use super::{DocumentFolder, Settings, durable};
use crate::Error;
use crate::error::io_error;

/// The file the program locks, in the data folder. It is never deleted: another program may be waiting on it. Not
/// the settings file, which an editor may replace by renaming another file into its place.
const LOCK: &str = "lock";

/// The folder of the documents' folders, in the data folder.
const DOCUMENTS: &str = "documents";

/// The data folder, locked for this program until dropped.
#[derive(Debug)]
pub struct DataFolder {
    path: PathBuf,
    settings: Settings,
    /// Held open for the lock; the system releases it when the program ends, a crash included.
    _lock: File,
}

impl DataFolder {
    /// Locks the data folder at `path`, made if it is missing, and reads its settings, written with the defaults
    /// if there are none.
    ///
    /// # Errors
    ///
    /// [`Error::Locked`] when another program holds the folder; otherwise when the folder, its lock or its settings
    /// cannot be read or written, or the settings are not what this program writes.
    pub fn lock(path: impl Into<PathBuf>) -> Result<Self, Error> {
        let path = path.into();
        durable::make_folder(&path)?;
        let lock_path = path.join(LOCK);
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lock_path)
            .map_err(io_error(&lock_path))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(Error::Locked { path }),
            Err(TryLockError::Error(source)) => return Err(io_error(&lock_path)(source)),
        }
        let settings = Settings::load(&path)?;
        Ok(Self {
            path,
            settings,
            _lock: lock,
        })
    }

    /// The settings, as read when the folder was locked.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Opens the folder of the document `id`, `<data>/documents/<id>/`, for a new opening of its replica.
    ///
    /// # Errors
    ///
    /// [`Error::NotADocumentId`] when `id` is not made only of ASCII letters, digits, `-` and `_`; otherwise as
    /// [`DocumentFolder::open`].
    pub fn open_document(&self, id: &str) -> Result<DocumentFolder, Error> {
        Self::check_document_id(id)?;
        DocumentFolder::open(self.path.join(DOCUMENTS).join(id))
    }

    /// Checks that `id` is a document's id: made only of ASCII letters, digits, `-` and `_`, so that it names no
    /// other folder.
    ///
    /// # Errors
    ///
    /// [`Error::NotADocumentId`] when it is not.
    pub fn check_document_id(id: &str) -> Result<(), Error> {
        let safe = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        if id.is_empty() || !id.chars().all(safe) {
            return Err(Error::NotADocumentId);
        }
        Ok(())
    }
}

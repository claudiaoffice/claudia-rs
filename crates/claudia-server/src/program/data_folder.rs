//! The data folder (D3084): the settings and every document's folder, used by one program at a time.

use std::fs::{File, TryLockError};
use std::path::PathBuf;

use super::{DocumentFolder, DocumentId, Settings, document_folder, durable};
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
    /// [`Error::NotADocumentId`] when `id` is not a document's id (D3110); otherwise as [`DocumentFolder::open`].
    pub fn open_document(&self, id: &str) -> Result<DocumentFolder, Error> {
        let document: DocumentId = id.parse()?;
        Ok(DocumentFolder::open(self.path.join(DOCUMENTS).join(id))?.of_document(document))
    }

    /// Makes the folder of the new document `id`, `<data>/documents/<id>/`, for the opening that creates it (D3110).
    ///
    /// # Errors
    ///
    /// As [`DocumentFolder::create`], when the folder exists already among them.
    pub(crate) fn create_document(&self, id: DocumentId) -> Result<DocumentFolder, Error> {
        DocumentFolder::create(self.path.join(DOCUMENTS).join(id.to_string()), id)
    }

    /// Whether the data folder holds the document `id`: its folder with a document's file in it. Makes nothing.
    #[must_use]
    pub fn has_document(&self, id: &str) -> bool {
        Self::check_document_id(id).is_ok() && self.path.join(DOCUMENTS).join(id).join(document_folder::FILE).is_file()
    }

    /// The ids of the documents in the data folder, in order: each folder of `<data>/documents/` whose name is a
    /// document's id and which holds a document's file. Anything else there is passed over.
    ///
    /// # Errors
    ///
    /// When the folder of the documents cannot be read.
    pub fn document_ids(&self) -> Result<Vec<String>, Error> {
        let documents = self.path.join(DOCUMENTS);
        let entries = match std::fs::read_dir(&documents) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(io_error(&documents)(error)),
        };
        let mut ids = Vec::new();
        for entry in entries {
            let entry = entry.map_err(io_error(&documents))?;
            // A name that is not UTF-8 is no document's id: its lossy form has a character no id has.
            let id = entry.file_name().to_string_lossy().into_owned();
            if self.has_document(&id) {
                ids.push(id);
            } else if entry.path().join(document_folder::FILE).is_file() {
                // Not its name, which may be a document's id in another form (§6).
                tracing::warn!("a document's folder is not named by a document's id and is passed over");
            }
        }
        ids.sort();
        Ok(ids)
    }

    /// Checks that `id` is a document's id in its one form (D3110), which names no other folder.
    ///
    /// # Errors
    ///
    /// [`Error::NotADocumentId`] when it is not.
    pub fn check_document_id(id: &str) -> Result<(), Error> {
        id.parse::<DocumentId>().map(|_| ())
    }
}

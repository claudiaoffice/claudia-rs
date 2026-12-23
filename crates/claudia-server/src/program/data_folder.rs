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

    /// The folder itself.
    pub(crate) fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// The settings, as read when the folder was locked.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Names the author `name` for this program's run, in place of the settings' name; the settings file is left as
    /// it is.
    pub(crate) fn name_the_author(&mut self, name: String) {
        self.settings.name_the_author(name);
    }

    /// Opens the folder of the document `id`, `<data>/documents/<id>/`, for a new opening of its replica.
    ///
    /// # Errors
    ///
    /// As [`DocumentFolder::open`].
    pub fn open_document(&self, id: DocumentId) -> Result<DocumentFolder, Error> {
        Ok(DocumentFolder::open(self.path.join(DOCUMENTS).join(id.to_string()))?.of_document(id))
    }

    /// Makes the folder of the new document `id`, `<data>/documents/<id>/`, for the opening that creates it (D3110),
    /// its author named `author_name` there if that is not empty (D3098).
    ///
    /// # Errors
    ///
    /// As [`DocumentFolder::create`], when the folder exists already among them.
    pub(crate) fn create_document(&self, id: DocumentId, author_name: &str) -> Result<DocumentFolder, Error> {
        DocumentFolder::create(self.path.join(DOCUMENTS).join(id.to_string()), id, author_name)
    }

    /// Whether the data folder holds the document `id`: its folder with a document's file in it. Makes nothing.
    #[must_use]
    pub fn has_document(&self, id: DocumentId) -> bool {
        self.path
            .join(DOCUMENTS)
            .join(id.to_string())
            .join(document_folder::FILE)
            .is_file()
    }

    /// The ids of the documents in the data folder, in order: each folder of `<data>/documents/` whose name is a
    /// document's id in its one form (D3110) and which holds a document's file. Anything else there is passed over: the
    /// names are parsed here, and nowhere further in.
    ///
    /// # Errors
    ///
    /// When the folder of the documents cannot be read.
    pub fn document_ids(&self) -> Result<Vec<DocumentId>, Error> {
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
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Ok(id) = name.parse()
                && self.has_document(id)
            {
                ids.push(id);
            } else if entry.path().join(document_folder::FILE).is_file() {
                // Not its name, which may be a document's id in another form (§6).
                tracing::warn!("a document's folder is not named by a document's id and is passed over");
            }
        }
        ids.sort();
        Ok(ids)
    }
}

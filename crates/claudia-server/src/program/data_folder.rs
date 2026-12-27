//! The data folder (D3084): the settings and what this device keeps of each document for itself, used by one program at a
//! time; and the working folder its settings name, where the documents' files are (D3220, D3222).

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};

use super::document_folder::{self, Opened};
use super::working_folder::{FileInFolder, WorkingFolder};
use super::{DocumentFolder, DocumentId, Settings, durable};
use crate::Error;
use crate::error::io_error;

/// The file the program locks, in the data folder. It is never deleted: another program may be waiting on it. Not
/// the settings file, which an editor may replace by renaming another file into its place.
const LOCK: &str = "lock";

/// The folder of the documents' folders, in the data folder.
const DOCUMENTS: &str = "documents";

/// The working folder's name, where the settings name none: in the person's documents, or in a data folder named on the
/// command line (D3222).
pub(super) const WORKING: &str = "Claudia";

/// The data folder and its working folder, both locked for this program until dropped.
#[derive(Debug)]
pub struct DataFolder {
    path: PathBuf,
    settings: Settings,
    working: WorkingFolder,
    /// Held open for the lock; the system releases it when the program ends, a crash included.
    _lock: File,
}

/// A document's folder made for a document new here, and whether this made the folder itself, which is removed again
/// when the document cannot be made.
#[derive(Debug)]
pub(crate) struct NewDocument {
    pub(crate) folder: DocumentFolder,
    pub(crate) undo: Undo,
}

/// What to take away when a document new here cannot be made.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Undo {
    id: DocumentId,
    /// Whether the document's folder was made for it; one from before stays.
    folder_too: bool,
}

impl DataFolder {
    /// Locks the data folder at `path`, made if it is missing, and reads its settings, written with the defaults
    /// if there are none. Then locks the working folder the settings name, else the folder `Claudia` inside `path`, and
    /// looks at the documents in it.
    ///
    /// # Errors
    ///
    /// [`Error::Locked`] when another program holds the folder, and [`Error::WorkingFolderLocked`] when one holds the
    /// working folder; otherwise when either folder, its lock or the settings cannot be read or written, or the settings
    /// are not what this program writes.
    pub fn lock(path: impl Into<PathBuf>) -> Result<Self, Error> {
        Self::lock_with(path, None)
    }

    /// As [`lock`](Self::lock), with `usual_working_folder` as the working folder where the settings name none.
    ///
    /// # Errors
    ///
    /// As [`lock`](Self::lock).
    pub fn lock_with(path: impl Into<PathBuf>, usual_working_folder: Option<PathBuf>) -> Result<Self, Error> {
        let path = path.into();
        durable::make_folder(&path)?;
        let Some(lock) = durable::lock(&path.join(LOCK))? else {
            return Err(Error::Locked { path });
        };
        let settings = Settings::load(&path)?;
        let working = settings
            .working_folder()
            .map(Path::to_owned)
            .or(usual_working_folder)
            .unwrap_or_else(|| path.join(WORKING));
        let data = Self {
            working: WorkingFolder::lock(working)?,
            path,
            settings,
            _lock: lock,
        };
        data.look()?;
        Ok(data)
    }

    /// The folder itself.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// The working folder, where the documents' files are (D3222).
    #[must_use]
    pub fn working_folder(&self) -> &Path {
        self.working.path()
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

    /// Opens the folder of the document `id`, `<data>/documents/<id>/`, for a new opening of the replica in its claudia
    /// file, whose name it keeps as the one last worked on. A document this device has nothing of its own for came from
    /// elsewhere, and counts as having met another device (D3226).
    ///
    /// # Errors
    ///
    /// [`Error::NoSuchDocument`] when no file of the working folder holds it; otherwise as [`DocumentFolder::open`].
    pub fn open_document(&self, id: DocumentId) -> Result<DocumentFolder, Error> {
        let file = self.working.file_of(id).ok_or(Error::NoSuchDocument)?;
        let folder = self.folder_of(id);
        if document_folder::file_name(&folder)?.is_none() {
            // Before the name is kept, so that a crash in between is made good at the next opening.
            document_folder::keep_that_it_came_from_elsewhere(&folder)?;
        }
        if let Some(name) = file.file_name() {
            document_folder::keep_file_name(&folder, &name.to_string_lossy())?;
        }
        Ok(DocumentFolder::open(folder, file)?.of_document(id))
    }

    /// Makes the folder and the claudia file of the new document `id`, called `name`, for the opening that creates it
    /// (D3110), its author named `author_name` there if that is not empty (D3098).
    ///
    /// # Errors
    ///
    /// When the document's folder exists already, so that no document is ever created in another's; when it or the file
    /// cannot be made, or the system gives no random numbers. Then nothing of the document is left.
    pub(crate) fn create_document(&self, id: DocumentId, name: &str, author_name: &str) -> Result<NewDocument, Error> {
        let folder = self.folder_of(id);
        let documents = self.path.join(DOCUMENTS);
        durable::make_folder(&documents)?;
        // Not `make_folder`: making a folder that exists fails, which no other way of making it does.
        std::fs::create_dir(&folder).map_err(io_error(&folder))?;
        let undo = Undo { id, folder_too: true };
        durable::sync_folder(&documents)
            .map_err(io_error(&documents))
            .and_then(|()| self.make_file(id, name))
            .and_then(|file| DocumentFolder::open_new(folder, file, id, author_name))
            .map(|folder| NewDocument { folder, undo })
            .inspect_err(|_| self.undo(undo))
    }

    /// Makes the claudia file of the document `id`, called `name`, which comes from another device (D3190), and opens its
    /// folder for an opening of this device's own. A folder left from when the document was here before keeps its author.
    ///
    /// # Errors
    ///
    /// [`Error::FileChanging`] when a file of the document came into the working folder meanwhile, which is taken instead: what
    /// is kept of the document here fits that file, and stays. Otherwise when the folder or the file cannot be made, or the
    /// system gives no random numbers. Then no file is left.
    pub(crate) fn take_in_document(&self, id: DocumentId, name: &str) -> Result<NewDocument, Error> {
        // Also one that cannot be read, or not yet: whoever asks for the document next is told so.
        if self.look_for(id).is_err() || self.has_document(id) {
            return Err(Error::FileChanging);
        }
        let folder = self.folder_of(id);
        let undo = Undo {
            id,
            folder_too: !folder.is_dir(),
        };
        document_folder::forget_the_file_before(&folder, id)
            .and_then(|()| self.make_file(id, name))
            .and_then(|file| DocumentFolder::open(folder, file))
            .map(|folder| NewDocument {
                folder: folder.of_document(id),
                undo,
            })
            .inspect_err(|_| self.undo(undo))
    }

    /// Makes the claudia file of the document `id`, called `name`; its name is in the document's folder before it is made
    /// (D3224).
    fn make_file(&self, id: DocumentId, name: &str) -> Result<PathBuf, Error> {
        let folder = self.folder_of(id);
        self.working.make(id, name, |file_name| {
            document_folder::keep_file_name(&folder, file_name)
        })
    }

    /// Takes away what was made for a document that could not be made: its file, if it holds nothing, and its folder. A
    /// file that cannot be removed keeps its folder, which names it to the [sweep](Self::sweep) of the next start.
    pub(crate) fn undo(&self, Undo { id, folder_too }: Undo) {
        if self.working.unmake(id) && folder_too {
            self.remove_folder(id);
        }
    }

    /// Removes the folder of the document `id`, if it is there.
    fn remove_folder(&self, id: DocumentId) {
        match std::fs::remove_dir_all(self.folder_of(id)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                // Not the folder, which names the document (coding standards §6).
                tracing::warn!("the folder of a document that could not be made could not be removed");
            }
            _ => {}
        }
    }

    /// Removes what creates and fetches that did not finish left, as after a crash (D3224): a claudia file with nothing in
    /// it that a document's folder names, and the folder too, unless the document was here before.
    ///
    /// # Errors
    ///
    /// When the folder of the documents' folders cannot be read.
    pub(crate) fn sweep(&self) -> Result<(), Error> {
        let documents = self.path.join(DOCUMENTS);
        let entries = match std::fs::read_dir(&documents) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(io_error(&documents)(error)),
        };
        let mut named: BTreeMap<String, Vec<DocumentId>> = BTreeMap::new();
        for entry in entries {
            let entry = entry.map_err(io_error(&documents))?;
            // Any other name is no folder this program made; a file that cannot be read is left for a person to look at,
            // with the folder it is in.
            if let Ok(id) = entry.file_name().to_string_lossy().parse()
                && let Ok(Some(name)) = document_folder::file_name(&self.folder_of(id))
            {
                named.entry(name).or_default().push(id);
            }
        }
        for (name, ids) in named {
            let mut opened = Vec::new();
            for &id in &ids {
                if let Ok(how) = document_folder::opened(&self.folder_of(id), id) {
                    opened.push((id, how));
                }
            }
            // Only a create leaves a file with no byte in it; under the name of a document that was here, it is a
            // person's copy that just begins.
            let may_have_no_byte = opened.iter().any(|(_, how)| *how == Opened::Never);
            let held_nothing = self.working.sweep(&name, may_have_no_byte);
            // Of several documents that name one file, all but one had it moved away: which one was being made cannot be
            // told, so every folder stays.
            if let ([_], [(id, how)]) = (&ids[..], &opened[..]) {
                self.sweep_folder(*id, *how, &name, held_nothing);
            }
        }
        Ok(())
    }

    /// Removes the folder of the document `id`, whose file is called `name`, if `opened` says that a create or fetch that
    /// did not finish left it; `held_nothing` says whether that file was there with nothing in it.
    fn sweep_folder(&self, id: DocumentId, opened: Opened, name: &str, held_nothing: bool) {
        let folder = self.folder_of(id);
        let never_made = match opened {
            Opened::Never => !self.working.has(name),
            // Its file may be elsewhere, with all of it: only one seen to hold nothing says that it was not made.
            Opened::ToCreate => held_nothing,
            Opened::Before => false,
        };
        // Whoever typed in it had it whole.
        if never_made && !document_folder::has_session(&folder) {
            tracing::info!("what a create that did not finish left was removed");
            self.remove_folder(id);
        }
    }

    /// Looks at the working folder for the documents in it.
    ///
    /// # Errors
    ///
    /// When the working folder cannot be read.
    pub(crate) fn look(&self) -> Result<(), Error> {
        self.working
            .look(|id| document_folder::file_name(&self.folder_of(id)).ok().flatten())
    }

    /// Looks at the working folder again for the document `id`, whose file may have been put back since the last look.
    ///
    /// # Errors
    ///
    /// When the working folder cannot be read; [`Error::SeveralFiles`] when several files of the document are there and none is
    /// in use; [`Error::FileChanging`] when a file of the document is there and does not count yet; and when the file this device last worked on is there but cannot be read,
    /// as one of a newer claudia: the document is not gone then.
    pub(crate) fn look_for(&self, id: DocumentId) -> Result<(), Error> {
        self.look()?;
        if self.has_document(id) {
            return Ok(());
        }
        match self.working.file_in_folder(id) {
            FileInFolder::Undecided => return Err(Error::SeveralFiles),
            FileInFolder::Changing(_) => return Err(Error::FileChanging),
            FileInFolder::Ready(_) | FileInFolder::JustGone | FileInFolder::Gone | FileInFolder::NotHere => {}
        }
        document_folder::file_name(&self.folder_of(id))?.map_or(Ok(()), |name| self.working.can_be_read(&name))
    }

    /// The working folder itself, for who follows its files.
    pub(crate) fn working(&self) -> &WorkingFolder {
        &self.working
    }

    /// Whether the working folder has a file of the document `id`, as last looked at.
    #[must_use]
    pub fn has_document(&self, id: DocumentId) -> bool {
        self.working.file_of(id).is_some()
    }

    /// The ids of the documents in the working folder, looked at now, in order: of each claudia file directly in it that
    /// holds one (D3220).
    ///
    /// # Errors
    ///
    /// When the working folder cannot be read.
    pub fn document_ids(&self) -> Result<Vec<DocumentId>, Error> {
        self.look()?;
        Ok(self.working.ids())
    }

    /// The folder of the document `id`, which may not exist.
    fn folder_of(&self, id: DocumentId) -> PathBuf {
        self.path.join(DOCUMENTS).join(id.to_string())
    }
}

#[cfg(test)]
mod tests {
    use claudia_core::replication::{Dot, OpeningId};

    use super::*;

    /// A document from another device that cannot be opened leaves nothing, except the folder this device had of it.
    #[test]
    fn a_document_taken_in_that_fails_leaves_only_what_was_here_before() {
        let path = std::env::temp_dir().join(format!("claudia-server-take-in-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let data = DataFolder::lock(&path).unwrap();
        let id = DocumentId::of_creating_step(Dot {
            opening: OpeningId::from_random(7),
            counter: 1,
        });
        let file = path.join(WORKING).join("Thesis.claudia");
        for was_here in [false, true] {
            if was_here {
                std::fs::create_dir_all(data.folder_of(id)).unwrap();
            }
            let taken_in = data.take_in_document(id, "Thesis").unwrap();
            assert!(file.is_file() && data.has_document(id));
            data.undo(taken_in.undo);
            assert!(!file.exists() && !data.has_document(id));
            assert_eq!(data.folder_of(id).is_dir(), was_here);
        }
        std::fs::remove_dir_all(&path).unwrap();
    }

    /// What fits only the file before must be gone before the document is taken in, or it would be taken for the new
    /// file's.
    #[test]
    fn a_document_is_not_taken_in_beside_what_cannot_be_forgotten() {
        let path = std::env::temp_dir().join(format!("claudia-server-forget-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let data = DataFolder::lock(&path).unwrap();
        let id = DocumentId::of_creating_step(Dot {
            opening: OpeningId::from_random(7),
            counter: 1,
        });
        // A folder in the session's place cannot be removed as a file.
        std::fs::create_dir_all(data.folder_of(id).join("session")).unwrap();
        let refused = data.take_in_document(id, "Thesis");
        let made = path.join(WORKING).join("Thesis.claudia").exists();
        std::fs::remove_dir_all(&path).unwrap();
        assert!(matches!(refused, Err(Error::Io { .. })), "{refused:?}");
        assert!(!made);
    }

    /// The names of documents reach no log through what is printed for debugging (coding standards §6).
    #[test]
    fn no_documents_name_is_in_what_debug_prints() {
        let path = std::env::temp_dir().join(format!("claudia-server-data-debug-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let data = DataFolder::lock(&path).unwrap();
        let id = DocumentId::of_creating_step(Dot {
            opening: OpeningId::from_random(7),
            counter: 1,
        });
        data.create_document(id, "Thesis", "").unwrap();
        let printed = format!("{data:?}");
        std::fs::remove_dir_all(&path).unwrap();
        assert!(
            printed.contains("WorkingFolder") && !printed.contains("Thesis"),
            "{printed}"
        );
    }
}

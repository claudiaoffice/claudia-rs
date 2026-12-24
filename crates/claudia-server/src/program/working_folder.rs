//! The working folder (D3220, D3222): where this device's documents are, each as one claudia file a person can copy,
//! back up and pass on. The only code that lists the folder; it opens no document.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use claudia_document_file::{JsonLinesStore, first_step};

use super::{DocumentId, durable, file_names};
use crate::Error;
use crate::error::io_error;

/// The file the program locks in the working folder, hidden where a dot hides a file: never deleted, as another program
/// may be waiting on it (D3084).
const LOCK: &str = ".claudia-lock";

/// The working folder, locked for this program until dropped.
pub(crate) struct WorkingFolder {
    path: PathBuf,
    /// Each document's file, as the folder was last looked at, and those made here since.
    files: Mutex<BTreeMap<DocumentId, PathBuf>>,
    /// Held open for the lock; the system releases it when the program ends, a crash included.
    _lock: File,
}

impl std::fmt::Debug for WorkingFolder {
    /// Leaves the documents' files out, which have the documents' names, so that they reach no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkingFolder")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl WorkingFolder {
    /// Locks the working folder at `path`, made if it is missing. No document in it is known until it is
    /// [looked at](Self::look).
    ///
    /// # Errors
    ///
    /// [`Error::WorkingFolderLocked`] when another program holds it; otherwise when the folder or its lock cannot be
    /// made.
    pub(crate) fn lock(path: PathBuf) -> Result<Self, Error> {
        durable::make_folder(&path)?;
        let Some(lock) = durable::lock(&path.join(LOCK))? else {
            return Err(Error::WorkingFolderLocked { path });
        };
        Ok(Self {
            path,
            files: Mutex::default(),
            _lock: lock,
        })
    }

    /// The folder itself.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Where the file of the document `id` is, as last known.
    pub(crate) fn file_of(&self, id: DocumentId) -> Option<PathBuf> {
        self.files().get(&id).cloned()
    }

    /// Looks at the folder: finds the document in each claudia file directly in it, by its first step (D3110). A file
    /// that names no document is passed over, and said in the log. Of two files of one document, the one is taken that
    /// `last_worked_on` names, else the first by name.
    ///
    /// # Errors
    ///
    /// When the folder cannot be read; what is known of it then stays.
    pub(crate) fn look(&self, last_worked_on: impl Fn(DocumentId) -> Option<String>) -> Result<(), Error> {
        let mut files = self.files();
        let mut found: BTreeMap<DocumentId, Vec<PathBuf>> = BTreeMap::new();
        // Those made here stay until they have a first step to be found by. Each file is read once, as its first step can
        // come meanwhile.
        let mut being_made = BTreeSet::new();
        for name in names_in(&self.path)? {
            let path = self.path.join(&name);
            if !file_names::is_claudia_file(&name) || !path.is_file() {
                continue;
            }
            match first_step(&path) {
                Ok(Some(step)) => found.entry(DocumentId::of_creating_step(step)).or_default().push(path),
                // One being made here now, whose first step is not in it yet.
                Ok(None) if files.values().any(|known| *known == path) => {
                    being_made.insert(path);
                }
                // Not its name, nor the error, which holds it: a document's name is its author's own words (§6).
                Ok(None) => tracing::warn!("a claudia file with nothing in it is passed over"),
                Err(_) => tracing::warn!("a claudia file that cannot be read is passed over"),
            }
        }
        files.retain(|_, path| being_made.contains(path));
        for (id, paths) in found {
            if paths.len() > 1 {
                tracing::warn!("two claudia files hold one document; claudia works on one of them");
            }
            let used = last_worked_on(id);
            let is_used = |path: &&PathBuf| path.file_name().and_then(|name| name.to_str()) == used.as_deref();
            if let Some(path) = paths.iter().find(is_used).or(paths.first()) {
                files.insert(id, path.clone());
            }
        }
        Ok(())
    }

    /// The documents known to be here, in the order of their ids.
    pub(crate) fn ids(&self) -> Vec<DocumentId> {
        self.files().keys().copied().collect()
    }

    /// Makes the file of the new document `id`, called `name`, with no step in it: under the first free name, never
    /// over a file already there (D3221). `before` is told each name before a file of it is made.
    ///
    /// # Errors
    ///
    /// When the folder cannot be read or written, or `before` fails; then no file is left.
    pub(crate) fn make(
        &self,
        id: DocumentId,
        name: &str,
        mut before: impl FnMut(&str) -> Result<(), Error>,
    ) -> Result<PathBuf, Error> {
        let taken: BTreeSet<String> = names_in(&self.path)?
            .iter()
            .map(|name| file_names::compared(name))
            .collect();
        let mut number = 0;
        loop {
            number += 1;
            let file_name = file_names::numbered(name, number);
            if taken.contains(&file_names::compared(&file_name)) {
                continue;
            }
            before(&file_name)?;
            let path = self.path.join(&file_name);
            match JsonLinesStore::make(&path) {
                Ok(()) => {
                    self.files().insert(id, path.clone());
                    return Ok(path);
                }
                // Taken since, or by a name this file system holds for the same.
                Err(claudia_document_file::Error::Io { source, .. })
                    if source.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => {
                    remove_if_empty(&path);
                    return Err(Error::Document(Box::new(error)));
                }
            }
        }
    }

    /// Forgets the document `id`, whose create failed, and removes its file if it still holds nothing. Whether none is
    /// left.
    pub(crate) fn unmake(&self, id: DocumentId) -> bool {
        let Some(path) = self.files().remove(&id) else {
            return true;
        };
        remove_if_empty(&path);
        matches!(path.try_exists(), Ok(false))
    }

    /// Whether something is called `file_name` here, or it cannot be told.
    pub(crate) fn has(&self, file_name: &str) -> bool {
        !matches!(self.path.join(file_name).try_exists(), Ok(false))
    }

    /// Whether a file called `file_name`, if there is one, can be read as a claudia file.
    ///
    /// # Errors
    ///
    /// Why it cannot.
    pub(crate) fn can_be_read(&self, file_name: &str) -> Result<(), Error> {
        if !self.has(file_name) {
            return Ok(());
        }
        first_step(&self.path.join(file_name))
            .map(|_| ())
            .map_err(|error| Error::Document(Box::new(error)))
    }

    /// Removes the file called `file_name`, if it is a claudia file with nothing in it, as a create or a fetch that did not
    /// finish leaves one (D3224); one with no byte in it only if it `may_have_no_byte`. Whether it was one.
    pub(crate) fn sweep(&self, file_name: &str, may_have_no_byte: bool) -> bool {
        let path = self.path.join(file_name);
        if !may_have_no_byte && std::fs::metadata(&path).is_ok_and(|file| file.len() == 0) {
            return false;
        }
        let held_nothing = matches!(first_step(&path), Ok(None));
        remove_if_empty(&path);
        held_nothing
    }

    /// The files known, also after a thread panicked holding them: each change to them is whole.
    fn files(&self) -> MutexGuard<'_, BTreeMap<DocumentId, PathBuf>> {
        self.files.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The names of everything directly in `folder`, in order. A name that is not UTF-8 comes with its odd characters
/// replaced: it is still taken, and no file is found under it.
fn names_in(folder: &Path) -> Result<Vec<String>, Error> {
    let mut names = std::fs::read_dir(folder)
        .map_err(io_error(folder))?
        .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(io_error(folder))?;
    names.sort();
    Ok(names)
}

/// Removes the document's file at `path` if it has no step: a file with anything a person could miss is never removed.
fn remove_if_empty(path: &Path) {
    if matches!(first_step(path), Ok(None)) && std::fs::remove_file(path).is_err() {
        // Not the file, whose name is the document's (§6).
        tracing::warn!("a claudia file with nothing in it could not be removed");
    }
}

#[cfg(test)]
mod tests {
    use claudia_core::replication::{Dot, OpeningId};

    use super::*;

    /// A name that is taken only once the folder was listed, or that the file system holds for another's, is passed over
    /// too; any other failure is said.
    #[test]
    fn a_name_taken_meanwhile_is_passed_over_and_another_failure_is_said() {
        let path = std::env::temp_dir().join(format!("claudia-server-working-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let folder = WorkingFolder::lock(path.join("Claudia")).unwrap();
        let id = DocumentId::of_creating_step(Dot {
            opening: OpeningId::from_random(7),
            counter: 1,
        });
        let taken = folder.path().join("Thesis.claudia");
        let made = folder.make(id, "Thesis", |name| {
            if name == "Thesis.claudia" {
                std::fs::write(&taken, "Ana's own").unwrap();
            }
            Ok(())
        });
        assert_eq!(made.unwrap(), folder.path().join("Thesis 2.claudia"));
        assert_eq!(std::fs::read(&taken).unwrap(), b"Ana's own");
        // The folder goes away before the file is made.
        let away = path.join("away");
        let mut tries = 0;
        let failed = folder.make(id, "Letter", |_| {
            tries += 1;
            std::fs::rename(folder.path(), &away).map_err(io_error(&away))
        });
        std::fs::remove_dir_all(&path).unwrap();
        // Windows does not rename a folder with an open file in it: then that is what failed.
        assert!(
            matches!(failed, Err(Error::Document(_) | Error::Io { .. })),
            "{failed:?}"
        );
        assert_eq!(tries, 1, "no other name is tried");
    }
}

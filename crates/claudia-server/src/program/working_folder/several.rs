//! Several files of one document in the working folder (D3229): which there are, the person's choice of one, and the folder
//! the others are moved to.

use std::collections::BTreeSet;
use std::fs::File;
use std::path::{Path, PathBuf};

use super::{Here, Stamp, WorkingFolder, is_settled, names_in};
use crate::Error;
use crate::error::io_error;
use crate::program::{DocumentId, durable, file_names};

/// The folder in the working folder that the files not chosen are moved to. claudia does not look into it.
pub(crate) const SET_ASIDE: &str = "Set aside";

/// One of the files of a document, as last looked at.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct FileOfDocument {
    pub(crate) path: PathBuf,
    /// Its name in the working folder.
    pub(crate) name: String,
    /// Whether claudia works on it.
    pub(crate) in_use: bool,
    /// By what it is known whether it has changed.
    pub(crate) stamp: Stamp,
}

impl WorkingFolder {
    /// The documents with several files, none of them in use, in the order of their ids.
    pub(crate) fn undecided(&self) -> Vec<DocumentId> {
        self.files().undecided.iter().copied().collect()
    }

    /// Whether the document `id` has several files, none of them in use.
    pub(crate) fn is_undecided(&self, id: DocumentId) -> bool {
        self.files().undecided.contains(&id)
    }

    /// The files of the document `id` that count, by name.
    pub(crate) fn files_of(&self, id: DocumentId) -> Vec<FileOfDocument> {
        self.files_that(id, true)
    }

    /// Whether a file of the document `id` is there that does not count yet, as it is still being written to.
    pub(crate) fn has_a_file_settling(&self, id: DocumentId) -> bool {
        !self.files_that(id, false).is_empty()
    }

    /// The files of the document `id` that are `settled`, or those that are not. The one in use always is: claudia itself
    /// writes to it.
    fn files_that(&self, id: DocumentId, settled: bool) -> Vec<FileOfDocument> {
        let (used, seen) = {
            let files = self.files();
            let used = files.here.get(&id).map(|here| here.path.clone());
            let seen = files.seen.iter().filter(|(_, file)| file.document == Some(id));
            let seen: Vec<_> = seen.map(|(path, file)| (path.clone(), file.clone())).collect();
            (used, seen)
        };
        // Not under the lock, as whether a file settled is read from the disk.
        seen.into_iter()
            .filter_map(|(path, file)| {
                let in_use = used.as_ref() == Some(&path);
                let name = path.file_name()?.to_string_lossy().into_owned();
                (settled == (in_use || is_settled(&path, &file))).then_some(FileOfDocument {
                    path,
                    name,
                    in_use,
                    stamp: file.stamp,
                })
            })
            .collect()
    }

    /// Takes `file` as the one claudia works on, of the document `id`: nobody vouches for it yet.
    ///
    /// # Errors
    ///
    /// [`Error::FileChanging`] when it is no longer as it was looked at.
    pub(crate) fn choose(&self, id: DocumentId, file: &FileOfDocument) -> Result<(), Error> {
        let _changing = self.changing();
        if Stamp::of(&file.path) != Some(file.stamp) {
            return Err(Error::FileChanging);
        }
        let chosen = Here {
            path: file.path.clone(),
            stamp: Some(file.stamp),
            vouched: false,
            settled: true,
            missed_since: None,
        };
        let mut files = self.files();
        files.here.insert(id, chosen);
        files.undecided.remove(&id);
        files.gone.remove(&id);
        Ok(())
    }

    /// Moves the files of the document `id` called `names` to the folder [`SET_ASIDE`], each under its own name or, when that
    /// is taken there, numbered. Passes over what is no file of this document as last looked at, or is gone, and always the
    /// file in use.
    ///
    /// # Errors
    ///
    /// When the folder cannot be made, or a file cannot be moved; those moved before it stay moved.
    pub(crate) fn set_aside(&self, id: DocumentId, names: &[String]) -> Result<(), Error> {
        let _changing = self.changing();
        let folder = self.path.join(SET_ASIDE);
        let to_go = |file: &FileOfDocument| !file.in_use && names.contains(&file.name) && file.path.exists();
        let to_move: Vec<_> = self.files_of(id).into_iter().filter(to_go).collect();
        if to_move.is_empty() {
            return Ok(());
        }
        durable::make_folder(&folder)?;
        for file in to_move {
            move_into(&folder, &file)?;
            self.files().seen.remove(&file.path);
        }
        // Both, so that a power cut leaves the file in one of them.
        for folder in [&folder, &self.path] {
            durable::sync_folder(folder).map_err(io_error(folder))?;
        }
        Ok(())
    }
}

/// Moves `file` into `folder` under the first free name, never over another file (D3223): the name is taken first, by an empty
/// file, as no system moves a file only where nothing is.
fn move_into(folder: &Path, file: &FileOfDocument) -> Result<(), Error> {
    let taken: BTreeSet<String> = names_in(folder)?
        .iter()
        .map(|name| file_names::compared(name))
        .collect();
    let mut number = 0;
    loop {
        number += 1;
        let name = file_names::renumbered(&file.name, number);
        if taken.contains(&file_names::compared(&name)) {
            continue;
        }
        let to = folder.join(name);
        match File::create_new(&to) {
            Ok(_) => {}
            // Taken since, or by a name this file system holds for the same.
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(io_error(&to)(error)),
        }
        return std::fs::rename(&file.path, &to).map_err(|error| {
            let _ = std::fs::remove_file(&to);
            io_error(&file.path)(error)
        });
    }
}

#[cfg(test)]
mod tests {
    use claudia_core::replication::{Dot, OpeningId};
    use claudia_core::storage::{SealedStep, Store};
    use claudia_document_file::JsonLinesStore;

    use super::*;

    /// Must not break: E18.13. While one look reads the disk, a document has the files the last one found: a person who opens it
    /// at that moment is asked all the same.
    #[test]
    fn must_not_break_a_document_keeps_its_files_while_the_folder_is_looked_at() {
        let path = std::env::temp_dir().join(format!("claudia-server-while-looked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let folder = WorkingFolder::lock(path.join("Claudia")).unwrap();
        let step = Dot {
            opening: OpeningId::from_random(7),
            counter: 1,
        };
        let one = folder.path().join("One.claudia");
        JsonLinesStore::make(&one).unwrap();
        let mut store = JsonLinesStore::open(&one, path.join("session")).unwrap();
        store
            .append(SealedStep {
                id: step,
                bytes: vec![1],
            })
            .unwrap();
        drop(store);
        std::fs::copy(&one, folder.path().join("Two.claudia")).unwrap();
        folder.look(|_| None).unwrap();
        let meanwhile = std::cell::Cell::new(None);
        folder
            .look(|id| {
                meanwhile.set(Some(folder.files_of(id).len()));
                None
            })
            .unwrap();
        let chosen = &folder.files_of(DocumentId::of_creating_step(step))[0];
        std::fs::write(&chosen.path, "written over").unwrap();
        let changed = folder.choose(DocumentId::of_creating_step(step), chosen);
        std::fs::remove_dir_all(&path).unwrap();
        assert_eq!(meanwhile.get(), Some(2));
        assert!(matches!(changed, Err(Error::FileChanging)), "not as it was looked at");
    }
}

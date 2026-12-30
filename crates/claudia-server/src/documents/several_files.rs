//! A document with several files in the working folder (D3229): what the person is told of each as they open the document,
//! and going on with the one they choose, the others set aside.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use claudia_core::storage::Store;
use tokio::sync::oneshot;

use super::{Documents, HostState, blocking, wait_for_the_end};
use crate::Error;
use crate::host::{DocumentOverview, WindowRequest, read_overview};
use crate::program::{DocumentId, FileInFolder, FileOfDocument};

/// How long the person's question waits for files still being copied: longer than a copy that stalled does until it counts
/// (D3225).
const SETTLED_WITHIN: Duration = Duration::from_secs(12);

/// How often the working folder is looked at meanwhile.
const LOOK_EVERY: Duration = Duration::from_millis(500);

/// How long a document host may take to close, and to open the file chosen, until the person is asked to try again: no look at
/// the folder happens meanwhile.
const OPENED_WITHIN: Duration = Duration::from_secs(30);

/// One of a document's files, as the person is told of it.
#[derive(Clone, PartialEq, Eq)]
pub struct DocumentFile {
    /// Its name in the working folder.
    pub name: String,
    /// When a device last kept a step in it, as its cover says, in whole seconds since 1970; `None` when it cannot be read.
    pub changed: Option<u64>,
    /// Whether claudia works on it.
    pub in_use: bool,
}

impl std::fmt::Debug for DocumentFile {
    /// Leaves the name out, which is the document's, so that it reaches no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DocumentFile")
            .field("changed", &self.changed)
            .field("in_use", &self.in_use)
            .finish_non_exhaustive()
    }
}

/// Why claudia does not go on with the file chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceRefusal {
    /// The files are no longer as the person was told, or still change: they are to be asked again.
    Changed,
    /// A window of this device has the document open, on another file.
    OpenInAWindow,
    /// It cannot be read, or not be opened. No file was moved.
    CannotBeOpened,
    /// claudia goes on with it, but not every other file could be moved.
    CannotBeSetAside,
}

/// What was read from files, by which it need not be read again until they change: files nobody works on seldom do. Names of
/// documents are in it: never log it (coding standards §6).
#[derive(Default)]
pub(super) struct FilesRead(Mutex<HashMap<PathBuf, (FileOfDocument, Option<FileRead>)>>);

/// What a file says, and how many steps it has: of two copies that say they changed at the same time, the one with more is the newer.
type FileRead = (DocumentOverview, usize);

impl std::fmt::Debug for FilesRead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FilesRead").finish_non_exhaustive()
    }
}

impl FilesRead {
    /// What `file` of the document `id` says, read now unless it was read as it is; `None` when it cannot be read.
    fn overview(&self, id: DocumentId, file: &FileOfDocument) -> Option<FileRead> {
        let read = || self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((as_read, overview)) = read().get(&file.path)
            && as_read.stamp == file.stamp
        {
            return overview.clone();
        }
        // Not under the lock, as a long file takes a while.
        let overview = read_overview(id, &file.path).ok();
        read().insert(file.path.clone(), (file.clone(), overview.clone()));
        overview
    }
}

impl<S: Store + Send + 'static> Documents<S>
where
    S::Error: Send + Sync + 'static,
{
    /// The files of the document `id` in the working folder, looked at now: the one in use first, then the one changed last.
    /// Waits for files still being copied when none is in use, as they may be the ones to choose from.
    ///
    /// # Errors
    ///
    /// When the working folder cannot be read.
    pub async fn files_of(&self, id: DocumentId) -> Result<Vec<DocumentFile>, Error> {
        let deadline = tokio::time::Instant::now() + SETTLED_WITHIN;
        loop {
            self.look_again().await?;
            let working = self.data.working();
            let waits = working.file_in_folder(id) == FileInFolder::Undecided && working.has_a_file_settling(id);
            if !waits || tokio::time::Instant::now() >= deadline {
                break;
            }
            tokio::time::sleep(LOOK_EVERY).await;
        }
        let mut files: Vec<_> = self
            .read_files(id)
            .await
            .into_iter()
            .map(|(file, read)| {
                let (overview, steps) = read.unzip();
                let file = DocumentFile {
                    name: file.name,
                    changed: overview.map(|known| known.changed),
                    in_use: file.in_use,
                };
                (file, steps)
            })
            .collect();
        files.sort_by_key(|(file, steps)| Reverse((file.in_use, file.changed, *steps)));
        Ok(files.into_iter().map(|(file, _)| file).collect())
    }

    /// Goes on working on the file called `name` of the document `id`, and then moves those of its files that `others` names
    /// to the folder "Set aside" in the working folder. The file is opened first, so that a file that cannot be opened moves
    /// none.
    ///
    /// # Errors
    ///
    /// Why it does not.
    pub async fn go_on_with(&self, id: DocumentId, name: &str, others: Vec<String>) -> Result<(), ChoiceRefusal> {
        self.look_again().await.map_err(|_| ChoiceRefusal::Changed)?;
        // No look in between, which could find the document's file changed or gone.
        let _no_look = self.looking.lock().await;
        let files = self.data.working().files_of(id);
        let used = files.iter().find(|file| file.in_use).map(|file| file.name.clone());
        let file = files.into_iter().find(|file| file.name == name);
        let file = file.ok_or(ChoiceRefusal::Changed)?;
        if file.in_use {
            self.opened_now(id).await?;
        } else {
            self.change_to(id, &file).await?;
            if let Err(refusal) = self.opened_now(id).await {
                self.go_back_to(id, used).await;
                return Err(refusal);
            }
        }
        let data = Arc::clone(&self.data);
        let moved = blocking(move || data.working().set_aside(id, &others)).await;
        moved.map_err(|_| {
            // Not the error, which names the file (coding standards §6).
            tracing::warn!("a file of a document with several could not be set aside");
            ChoiceRefusal::CannotBeSetAside
        })
    }

    /// Makes `file` the one claudia works on, of the document `id`: its document host, if one runs, ends.
    async fn change_to(&self, id: DocumentId, file: &FileOfDocument) -> Result<(), ChoiceRefusal> {
        let running = {
            let documents = self.documents();
            let host = documents.get(&id).and_then(|document| document.host.as_ref());
            host.filter(|host| host.state() == HostState::Running)
                .map(|host| (host.windows.clone(), host.state.clone()))
        };
        if let Some((windows, _)) = &running {
            let (answer, answered) = oneshot::channel();
            let _ = windows.send(WindowRequest::Overview { answer });
            let answered = tokio::time::timeout(OPENED_WITHIN, answered).await;
            // The question is dropped when the document host ends, or waits for a first replica: it has no window then.
            if answered
                .map_err(|_| ChoiceRefusal::Changed)?
                .is_ok_and(|known| known.windows > 0)
            {
                return Err(ChoiceRefusal::OpenInAWindow);
            }
        }
        let (read, of) = (Arc::clone(&self.files_read), file.clone());
        if blocking(move || read.overview(id, &of)).await.is_none() {
            return Err(ChoiceRefusal::CannotBeOpened);
        }
        let working = self.data.working();
        working.choose(id, file).map_err(|_| ChoiceRefusal::Changed)?;
        if let Some((windows, state)) = running {
            let goes_on_with = Some(file.path.clone());
            let _ = windows.send(WindowRequest::LeaveFile { goes_on_with });
            let ended = tokio::time::timeout(OPENED_WITHIN, wait_for_the_end(state)).await;
            ended.map_err(|_| ChoiceRefusal::Changed)?;
        }
        Ok(())
    }

    /// Takes the file called `used` as the one claudia works on again, if there was one, as the one chosen could not be opened
    /// though it could be read.
    async fn go_back_to(&self, id: DocumentId, used: Option<String>) {
        let data = Arc::clone(&self.data);
        // Looked at anew: its document host may have written to it as it closed.
        let looked = blocking(move || data.look()).await;
        let files = self.data.working().files_of(id).into_iter();
        let file = files
            .filter(|_| looked.is_ok())
            .find(|file| Some(&file.name) == used.as_ref());
        if let Some(file) = file
            && self.data.working().choose(id, &file).is_ok()
        {
            // If it does not open either, the next window to attach is told why.
            let _ = self.opened_now(id).await;
        }
    }

    /// Completes once the document `id` is open.
    async fn opened_now(&self, id: DocumentId) -> Result<(), ChoiceRefusal> {
        let asked = self.ask_overview(id).await.map_err(|error| match error {
            Error::FileChanging => ChoiceRefusal::Changed,
            _ => ChoiceRefusal::CannotBeOpened,
        })?;
        match tokio::time::timeout(OPENED_WITHIN, asked).await {
            Ok(Ok(_)) => Ok(()),
            // The question is dropped when it could not be opened.
            Ok(Err(_)) => Err(ChoiceRefusal::CannotBeOpened),
            Err(_) => Err(ChoiceRefusal::Changed),
        }
    }

    /// What the list of documents says of the documents `ids`, each with several files: what the file changed last says, `None` when
    /// it was not read by `deadline`.
    pub(super) async fn overviews_of_files(
        &self,
        ids: Vec<DocumentId>,
        deadline: tokio::time::Instant,
    ) -> Vec<(DocumentId, Option<DocumentOverview>)> {
        let mut overviews = Vec::new();
        for id in ids {
            let read = tokio::time::timeout_at(deadline, self.read_files(id)).await;
            let files = read.unwrap_or_default().into_iter();
            let newest = files
                .filter_map(|(_, overview)| overview)
                .max_by_key(|(known, steps)| (known.changed, *steps))
                .map(|(known, _)| known);
            overviews.push((id, newest));
        }
        overviews
    }

    /// The files of the document `id`, each with what it says.
    async fn read_files(&self, id: DocumentId) -> Vec<(FileOfDocument, Option<FileRead>)> {
        let (data, read) = (Arc::clone(&self.data), Arc::clone(&self.files_read));
        blocking(move || {
            let files = data.working().files_of(id).into_iter();
            files
                .map(|file| {
                    let overview = read.overview(id, &file);
                    (file, overview)
                })
                .collect()
        })
        .await
    }
}

//! The documents follow the files in the working folder while the program runs (D3225): one that comes is opened, and one
//! that somebody changed, renamed or took away is closed, and opened again from what is there.

use std::sync::Arc;
use std::time::Duration;

use claudia_core::storage::Store;
use tokio::sync::{oneshot, watch};

use super::first_replica::NotHere;
use super::{Documents, HostState, wait_for_the_end};
use crate::Error;
use crate::host::WindowRequest;
use crate::program::{DocumentId, FileNow};

/// How often the working folder is looked at.
const LOOK_EVERY: Duration = Duration::from_secs(2);

/// How long a look waits for the document hosts it asked: one that takes longer, as while it reads a long file, is asked
/// again at the next look.
const ANSWERED_WITHIN: Duration = Duration::from_millis(500);

/// A document host asked whether its file is still as it left it.
struct Asked {
    id: DocumentId,
    /// The file asked about; `None` when it is gone.
    file: Option<FileNow>,
    answered: oneshot::Receiver<()>,
    state: watch::Receiver<HostState>,
}

impl<S: Store + Send + 'static> Documents<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Looks at the working folder every two seconds, and lets the documents follow what changed, until it is dropped or
    /// the program stops.
    pub async fn follow_files(&self) {
        let mut stopping = self.stopping.subscribe();
        // Said once until a look succeeds again, not every two seconds.
        let mut said = false;
        loop {
            tokio::select! {
                _ = stopping.wait_for(|stopping| *stopping) => return,
                () = tokio::time::sleep(LOOK_EVERY) => {}
            }
            let failed = self.look_again().await.is_err();
            if failed && !said {
                // Not the error, which names the folder.
                tracing::warn!("the working folder cannot be read; its documents stay as they were");
            }
            said = failed;
        }
    }

    /// Looks at the working folder now, and lets the documents follow what changed in it since the last look.
    ///
    /// # Errors
    ///
    /// When the working folder cannot be read: every document then stays as it is.
    pub async fn look_again(&self) -> Result<(), Error> {
        let _one_at_a_time = self.looking.lock().await;
        let data = Arc::clone(&self.data);
        match tokio::task::spawn_blocking(move || data.look()).await {
            Ok(looked) => looked?,
            Err(error) => std::panic::resume_unwind(error.into_panic()),
        }
        let deadline = tokio::time::Instant::now() + ANSWERED_WITHIN;
        for asked in self.follow() {
            let Ok(answer) = tokio::time::timeout_at(deadline, asked.answered).await else {
                continue;
            };
            let Some(file) = asked.file else {
                continue;
            };
            if answer.is_ok() {
                self.data.working().vouch(asked.id, &file);
            } else if tokio::time::timeout_at(deadline, wait_for_the_end(asked.state))
                .await
                .is_ok()
            {
                // Opened again at once when it was only renamed, so that its windows and the other devices hardly notice.
                // Refused while its file is still being written: a later look opens it.
                let _ = self.windows_channel(asked.id, NotHere::Refuse);
            }
        }
        Ok(())
    }

    /// Starts a document host for each document whose file came, or may be opened again, and asks each that runs and whose
    /// file is not known to be as it left it.
    fn follow(&self) -> Vec<Asked> {
        let working = self.data.working();
        let mut asked = Vec::new();
        let mut to_open = Vec::new();
        {
            let documents = self.documents();
            let host_of = |id: DocumentId| documents.get(&id).and_then(|document| document.host.as_ref());
            for id in working.ids() {
                let Some(file) = working.file_now(id) else {
                    continue;
                };
                match host_of(id).map(|host| (host, host.state())) {
                    Some((host, HostState::Running)) if !file.vouched => {
                        let (answer, answered) = oneshot::channel();
                        let path = Some(file.path.clone());
                        // One that ended meanwhile drops the answer.
                        let _ = host.windows.send(WindowRequest::CheckFile { file: path, answer });
                        asked.push(Asked {
                            id,
                            file: Some(file),
                            answered,
                            state: host.state.clone(),
                        });
                    }
                    // One that ended by itself, as after a panic, waits for a window (D3081).
                    Some((_, HostState::Running | HostState::Ended | HostState::StoreFailed)) => {}
                    Some((_, HostState::OpenFailed(_))) if file.vouched => {}
                    None | Some((_, HostState::FileChanged | HostState::OpenFailed(_))) => to_open.push(id),
                }
            }
            for (&id, document) in documents.iter().filter(|(id, _)| working.is_gone(**id)) {
                if let Some(host) = document.host.as_ref().filter(|host| host.state() == HostState::Running) {
                    let (answer, answered) = oneshot::channel();
                    let _ = host.windows.send(WindowRequest::CheckFile { file: None, answer });
                    asked.push(Asked {
                        id,
                        file: None,
                        answered,
                        state: host.state.clone(),
                    });
                }
            }
        }
        for id in to_open {
            // Refused while its file is still being written: a later look opens it.
            let _ = self.windows_channel(id, NotHere::Refuse);
        }
        asked
    }

    /// Whether the document `id`, which could not be opened, has another file than the one that could not.
    pub(super) fn has_another_file(&self, id: DocumentId) -> bool {
        self.data.working().file_now(id).is_some_and(|file| !file.vouched)
    }

    /// Completes once a document host of `id` runs that did not run as this was asked: at once never, also when one runs
    /// all along. For a dialler that waits, as the document was not here (D3164).
    pub(crate) async fn opened_again(&self, id: DocumentId) {
        let mut starts = self.starts.subscribe();
        if self.connection(id).is_some() {
            return std::future::pending().await;
        }
        // Fails only once these documents are gone.
        while starts.changed().await.is_ok() {
            if self.connection(id).is_some() {
                return;
            }
        }
        std::future::pending::<()>().await;
    }
}

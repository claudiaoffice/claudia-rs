//! The documents follow the files in the working folder while the program runs (D3225): one that comes is opened, and one
//! that somebody changed, renamed or took away is closed, and opened again from what is there.

use std::sync::Arc;
use std::time::Duration;

use claudia_core::storage::Store;
use tokio::sync::{oneshot, watch};

use super::first_replica::NotHere;
use super::{Documents, HostState, blocking, wait_for_the_end};
use crate::Error;
use crate::host::WindowRequest;
use crate::program::{DocumentId, FileNow};

/// How often the working folder is looked at.
const LOOK_EVERY: Duration = Duration::from_secs(2);

/// How long a look waits for the document hosts it asked: one that takes longer, as while it reads a long file, is asked
/// again at the next look.
const ANSWERED_WITHIN: Duration = Duration::from_millis(500);

/// A document host asked whether its file is still as it left it, or told to leave it.
struct Asked {
    id: DocumentId,
    /// The file asked about; `None` when it is gone, or none of several is in use.
    file: Option<FileNow>,
    /// Where it answers; `None` when it was told to leave its file.
    answered: Option<oneshot::Receiver<()>>,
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
        blocking(move || data.look()).await?;
        let deadline = tokio::time::Instant::now() + ANSWERED_WITHIN;
        for asked in self.follow() {
            let Some(answered) = asked.answered else {
                let _ = tokio::time::timeout_at(deadline, wait_for_the_end(asked.state)).await;
                continue;
            };
            let Ok(answer) = tokio::time::timeout_at(deadline, answered).await else {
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

    /// Starts a document host for each document whose file came, or may be opened again, and asks each that runs whether its
    /// file is as it left it.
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
                    // In the middle of a rename, maybe: the next look asks, or finds it gone.
                    Some((_, HostState::Running)) if file.missed => {}
                    // Also when the file looks as it did: a copy that keeps its time can look like the file before this
                    // document host wrote to it.
                    Some((host, HostState::Running)) => {
                        let (answer, answered) = oneshot::channel();
                        let path = Some(file.path.clone());
                        // One that ended meanwhile drops the answer.
                        let _ = host.windows.send(WindowRequest::CheckFile { file: path, answer });
                        asked.push(Asked {
                            id,
                            file: Some(file),
                            answered: Some(answered),
                            state: host.state.clone(),
                        });
                    }
                    // One that ended by itself, as after a panic, waits for a window (D3081).
                    Some((_, HostState::Ended | HostState::StoreFailed)) => {}
                    Some((_, HostState::OpenFailed(_))) if file.vouched => {}
                    None | Some((_, HostState::FileChanged | HostState::OpenFailed(_))) => to_open.push(id),
                }
            }
            for (&id, document) in documents.iter() {
                let undecided = working.is_undecided(id);
                if !undecided && !working.is_gone(id) {
                    continue;
                }
                if let Some(host) = document.host.as_ref().filter(|host| host.state() == HostState::Running) {
                    let answered = if undecided {
                        let _ = host.windows.send(WindowRequest::LeaveFile { goes_on_with: None });
                        None
                    } else {
                        let (answer, answered) = oneshot::channel();
                        let _ = host.windows.send(WindowRequest::CheckFile { file: None, answer });
                        Some(answered)
                    };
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

#[cfg(test)]
mod tests {
    use claudia_crypto::PasswordCost;
    use claudia_document_file::FileState;

    use super::*;
    use crate::host::WindowGone;
    use crate::new_document::new_document;
    use crate::program::DataFolder;

    /// A document host told that its file is gone, though it is there: as when a look found it gone just before a first
    /// replica made it. It goes on, instead of telling its windows for good that there is no such document.
    #[tokio::test]
    async fn a_document_host_whose_file_is_there_after_all_goes_on() {
        let folder = std::env::temp_dir().join(format!("claudia-server-not-gone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let documents = Documents::new(DataFolder::lock(&folder).unwrap()).with_password_cost(PasswordCost::cheap());
        let window = documents.create(new_document("Ana", "")).await.unwrap();
        let (windows, state) = documents.windows_channel(window.document(), NotHere::Refuse).unwrap();
        let ask = || {
            let (answer, answered) = oneshot::channel();
            windows.send(WindowRequest::CheckFile { file: None, answer }).unwrap();
            answered
        };
        assert!(ask().await.is_err());
        assert!(window.shown_text().await.is_some());
        assert_eq!(*state.borrow(), HostState::Running);
        std::fs::remove_file(documents.data().working().file_of(window.document()).unwrap()).unwrap();
        assert!(ask().await.is_err());
        assert_eq!(wait_for_the_end(state).await, HostState::FileChanged);
        documents.stop().await;
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// The file goes right after a look found it in its place, as in the middle of a rename: the window comes again by itself, and
    /// is not told for good that the file is gone.
    #[tokio::test]
    async fn a_file_that_goes_right_after_a_look_is_not_called_gone_yet() {
        let folder = std::env::temp_dir().join(format!("claudia-server-goes-after-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let documents = Documents::new(DataFolder::lock(&folder).unwrap()).with_password_cost(PasswordCost::cheap());
        let mut window = documents.create(new_document("Ana", "")).await.unwrap();
        let (windows, _) = documents.windows_channel(window.document(), NotHere::Refuse).unwrap();
        let file = documents.data().working().file_of(window.document()).unwrap();
        std::fs::remove_file(&file).unwrap();
        let (answer, _answered) = oneshot::channel();
        windows
            .send(WindowRequest::CheckFile {
                file: Some(file),
                answer,
            })
            .unwrap();
        while window.next_event().await.is_some() {}
        assert_eq!(window.why_gone().await, WindowGone::HostEnded);
        documents.stop().await;
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// A document host told to leave its file ends, though the file is as it left it: its windows connect again, to the file
    /// the document goes on with. When its file is gone as well, they are told that.
    #[tokio::test]
    async fn a_document_host_told_to_leave_its_file_ends_also_when_nothing_happened_to_it() {
        for (deleted, told) in [(false, WindowGone::HostEnded), (true, WindowGone::FileGone)] {
            let name = format!("claudia-server-leaves-{deleted}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = std::fs::remove_dir_all(&folder);
            let documents =
                Documents::new(DataFolder::lock(&folder).unwrap()).with_password_cost(PasswordCost::cheap());
            let mut window = documents.create(new_document("Ana", "")).await.unwrap();
            let (windows, state) = documents.windows_channel(window.document(), NotHere::Refuse).unwrap();
            if deleted {
                std::fs::remove_file(documents.data().working().file_of(window.document()).unwrap()).unwrap();
            }
            windows.send(WindowRequest::LeaveFile { goes_on_with: None }).unwrap();
            assert_eq!(wait_for_the_end(state).await, HostState::FileChanged);
            while window.next_event().await.is_some() {}
            assert_eq!(window.why_gone().await, told);
            documents.stop().await;
            std::fs::remove_dir_all(&folder).unwrap();
        }
    }

    /// A document host is not asked about its file while a look misses it, as in the middle of a rename, though it wrote to it
    /// since it last vouched for it: its windows stay.
    #[tokio::test]
    async fn a_document_host_is_not_asked_about_a_file_out_of_sight_for_a_moment() {
        let folder = std::env::temp_dir().join(format!("claudia-server-out-of-sight-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let documents = Documents::new(DataFolder::lock(&folder).unwrap()).with_password_cost(PasswordCost::cheap());
        let window = documents.create(new_document("Ana", "")).await.unwrap();
        let (_, state) = documents.windows_channel(window.document(), NotHere::Refuse).unwrap();
        // It is found written to, and nobody asked the document host yet.
        documents.data().look().unwrap();
        let (file, away) = (
            documents.data().working().file_of(window.document()).unwrap(),
            folder.join("away"),
        );
        std::fs::rename(&file, &away).unwrap();
        documents.look_again().await.unwrap();
        std::fs::rename(&away, &file).unwrap();
        documents.look_again().await.unwrap();
        assert!(window.shown_text().await.is_some());
        assert_eq!(*state.borrow(), HostState::Running);
        documents.stop().await;
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// A flush that failed closes the document until the program restarts, also when its file was moved too: what the system
    /// still holds of the failed line is not known (D3093, D3225).
    #[tokio::test]
    async fn a_failed_flush_closes_the_document_for_good_whatever_else_happened_to_its_file() {
        let folder = std::env::temp_dir().join(format!("claudia-server-failed-moved-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut documents =
            Documents::new(DataFolder::lock(&folder).unwrap()).with_password_cost(PasswordCost::cheap());
        documents.file_state = |_| FileState::Failed;
        let window = documents.create(new_document("Ana", "")).await.unwrap();
        let (windows, state) = documents.windows_channel(window.document(), NotHere::Refuse).unwrap();
        let (answer, _answered) = oneshot::channel();
        let file = Some(folder.join("elsewhere"));
        windows.send(WindowRequest::CheckFile { file, answer }).unwrap();
        assert_eq!(wait_for_the_end(state).await, HostState::StoreFailed);
        documents.stop().await;
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

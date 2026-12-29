//! The documents follow the files in the working folder while the program runs (D3225): one that comes is opened, and one
//! that somebody changed, renamed or took away is closed, and opened again from what is there.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use claudia_core::storage::Store;
use tokio::sync::{oneshot, watch};

use super::first_replica::NotHere;
use super::{Documents, HostState, StartedHost, blocking, wait_for_the_end};
use crate::Error;
use crate::host::WindowRequest;
use crate::program::{DocumentId, FileInFolder, FileNow};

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

/// What is done about a document after a look at the working folder.
#[derive(Debug, Clone, PartialEq, Eq)]
enum AfterALook {
    /// Nothing, until a later look or a window asks for more.
    LeaveAlone,
    /// A document host is started for it.
    Open,
    /// Its document host is asked whether this file is as it left it, or, when there is none, whether its file is gone.
    Ask(Option<FileNow>),
    /// Its document host is told to leave its file.
    End,
}

/// What is done about a document whose file stands as `file` says and whose last document host, if it had one, as `host` says
/// (D3225, D3229).
fn after_a_look(file: FileInFolder, host: Option<&HostState>) -> AfterALook {
    match host {
        Some(HostState::Running) => match file {
            // Also when the file looks as it did: a copy that keeps its time can look like the file before this document host
            // wrote to it.
            FileInFolder::Ready(file) | FileInFolder::Changing(Some(file)) => AfterALook::Ask(Some(file)),
            FileInFolder::Gone => AfterALook::Ask(None),
            FileInFolder::Undecided => AfterALook::End,
            // In the middle of a rename, maybe: the next look asks, or finds it gone. Or a first replica waits for its document.
            FileInFolder::Changing(None) | FileInFolder::NotHere => AfterALook::LeaveAlone,
        },
        None | Some(HostState::FileChanged) if matches!(file, FileInFolder::Ready(_)) => AfterALook::Open,
        // Another file than the one that could not be opened.
        Some(HostState::OpenFailed(_)) if matches!(&file, FileInFolder::Ready(file) if !file.vouched) => {
            AfterALook::Open
        }
        // One that ended by itself, as after a panic, waits for a window (D3081).
        None | Some(_) => AfterALook::LeaveAlone,
    }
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
        self.let_documents_follow().await;
        // Else another device whose connection was refused as one went waits its longest before it dials again (D3164), also when
        // the file is back. Compared with what was told last, as a document host can end right after the look that found its
        // file gone; one that is back counts only some looks later.
        let here = self.here();
        self.here_told.send_if_modified(|told| {
            let is_new = *told != here;
            *told = here;
            is_new
        });
        Ok(())
    }

    /// Lets the documents follow what the last look found.
    async fn let_documents_follow(&self) {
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
    }

    /// Starts a document host for each document whose file came, or may be opened again, and asks each that runs whether its
    /// file is as it left it.
    fn follow(&self) -> Vec<Asked> {
        let working = self.data.working();
        let mut asked = Vec::new();
        let mut to_open = Vec::new();
        {
            let documents = self.documents();
            let ids: BTreeSet<DocumentId> = working.ids().into_iter().chain(documents.keys().copied()).collect();
            for id in ids {
                let host = documents.get(&id).and_then(|document| document.host.as_ref());
                let state = host.map(StartedHost::state);
                let (request, file, answered) = match after_a_look(working.file_in_folder(id), state.as_ref()) {
                    AfterALook::LeaveAlone => continue,
                    AfterALook::Open => {
                        to_open.push(id);
                        continue;
                    }
                    AfterALook::Ask(file) => {
                        let (answer, answered) = oneshot::channel();
                        let path = file.as_ref().map(|file| file.path.clone());
                        (WindowRequest::CheckFile { file: path, answer }, file, Some(answered))
                    }
                    AfterALook::End => (WindowRequest::LeaveFile { goes_on_with: None }, None, None),
                };
                // Only one that runs is asked or told.
                let Some(host) = host else { continue };
                // One that ended meanwhile drops the answer.
                let _ = host.windows.send(request);
                asked.push(Asked {
                    id,
                    file,
                    answered,
                    state: host.state.clone(),
                });
            }
        }
        for id in to_open {
            // Refused while its file is still being written: a later look opens it.
            let _ = self.windows_channel(id, NotHere::Refuse);
        }
        asked
    }
}

#[cfg(test)]
mod tests {
    use claudia_document_file::FileState;
    use claudia_encrypt::PasswordCost;

    use super::*;
    use crate::host::{WindowGone, window_channels};
    use crate::new_document::new_document;
    use crate::program::DataFolder;
    use crate::sign_in::Founder;

    /// Every way a document's file can stand, after a look, with every way its document host can (D3225, D3229).
    #[test]
    fn what_follows_a_look_for_every_file_and_every_document_host() {
        let file = |vouched| FileNow {
            path: "Thesis.claudia".into(),
            vouched,
            stamp: None,
        };
        let files = [
            FileInFolder::Ready(file(true)),
            FileInFolder::Ready(file(false)),
            FileInFolder::Changing(Some(file(false))),
            FileInFolder::Changing(None),
            FileInFolder::Undecided,
            FileInFolder::Gone,
            FileInFolder::NotHere,
        ];
        let nothing = || [(); 7].map(|()| AfterALook::LeaveAlone);
        let opens = |which: &[usize]| {
            let mut all = nothing();
            for &at in which {
                all[at] = AfterALook::Open;
            }
            all
        };
        let running = [
            AfterALook::Ask(Some(file(true))),
            AfterALook::Ask(Some(file(false))),
            AfterALook::Ask(Some(file(false))),
            AfterALook::LeaveAlone,
            AfterALook::End,
            AfterALook::Ask(None),
            AfterALook::LeaveAlone,
        ];
        for (host, expected) in [
            (None, opens(&[0, 1])),
            (Some(HostState::Running), running),
            (Some(HostState::Ended), nothing()),
            (Some(HostState::StoreFailed), nothing()),
            (Some(HostState::FileChanged), opens(&[0, 1])),
            (Some(HostState::OpenFailed("damaged".into())), opens(&[1])),
        ] {
            for (stands, expected) in files.iter().zip(expected) {
                let follows = after_a_look(stands.clone(), host.as_ref());
                assert_eq!(follows, expected, "{stands:?}, {host:?}");
            }
        }
    }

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

    /// The document opens anew, as when its file was changed from outside: Ana signed in to it in this run of the program, so
    /// it is unlocked for her at once, before a window of hers comes (D3188).
    #[tokio::test]
    async fn a_document_that_opens_anew_is_still_unlocked_for_who_signed_in() {
        let folder = std::env::temp_dir().join(format!("claudia-server-unlocked-anew-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let documents = Documents::new(DataFolder::lock(&folder).unwrap()).with_password_cost(PasswordCost::cheap());
        let id = documents.create(new_document("Ana", "")).await.unwrap().document();
        let (windows, state) = documents.windows_channel(id, NotHere::Refuse).unwrap();
        windows.send(WindowRequest::LeaveFile { goes_on_with: None }).unwrap();
        assert_eq!(wait_for_the_end(state).await, HostState::FileChanged);
        // The file counts again once a second look finds it as the first did.
        let windows = loop {
            documents.data().look().unwrap();
            if let Ok((windows, _)) = documents.windows_channel(id, NotHere::Refuse) {
                break windows;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        };
        let ben = Founder::of(id, "Ben", "Garden-2028", PasswordCost::cheap()).unwrap();
        let (channels, _ends) = window_channels();
        let (answer, answered) = oneshot::channel();
        let user = ben.holder();
        windows.send(WindowRequest::Attach { user, channels, answer }).unwrap();
        let refused = answered.await.unwrap();
        assert!(matches!(refused, Err(Error::SignedInAsAnother(name)) if name.0 == "Ana"));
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

    /// The log says that a document has two files once, as long as it has them, and again when another comes later.
    #[tokio::test]
    async fn a_document_with_two_files_is_said_once_and_not_at_every_look() {
        let folder = std::env::temp_dir().join(format!("claudia-server-twice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let documents = Documents::new(DataFolder::lock(&folder).unwrap());
        let window = documents.create(new_document("Ana", "")).await.unwrap();
        assert!(window.shown_text().await.is_some());
        let file = documents.data().working().file_of(window.document()).unwrap();
        let copy = file.with_file_name("Copy.claudia");
        let log = crate::logged::Logged::from_now_on();
        let said_after = |looks: usize| {
            for _ in 0..looks {
                documents.data().look().unwrap();
            }
            log.lines()
                .iter()
                .filter(|line| line.contains("two claudia files"))
                .count()
        };
        assert_eq!(said_after(2), 0);
        std::fs::copy(&file, &copy).unwrap();
        assert_eq!(said_after(3), 1);
        std::fs::remove_file(&copy).unwrap();
        assert_eq!(said_after(1), 1);
        std::fs::copy(&file, &copy).unwrap();
        assert_eq!(said_after(2), 2);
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

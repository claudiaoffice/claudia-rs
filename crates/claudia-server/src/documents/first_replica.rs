//! First replicas (Taiga #1062, D3190, D3212): a document this device does not have, whose offer the person accepted, comes
//! from the places that have it; its document host makes its file only once its creating step came.

use std::collections::BTreeSet;

use claudia_core::storage::Store;
use tokio::sync::watch;

use super::{Documents, HostState, wait_for_the_end};
use crate::Error;
use crate::program::DocumentId;

/// How fetching a document ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FetchEnded {
    /// It was here already.
    Here,
    /// Its document host, or the program, ended by itself, or its file is being written: to be looked at again.
    LookAgain,
    /// It can't be kept here, as when the disk is full.
    Failed,
}

impl<S: Store + Send + 'static> Documents<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Fetches the document `id`: when it is not here, a document host waits for it (D3190), which makes its file only once
    /// its creating step comes from a place, and this completes when that document host ends.
    pub async fn fetch(&self, id: DocumentId) -> FetchEnded {
        if self.data.has_document(id) {
            return FetchEnded::Here;
        }
        // Its file may have been put back since the last look.
        let opened = match self.look_before_fetching(id).await {
            Ok(()) => self.windows_channel(id, NotHere::FirstReplica),
            Err(error) => Err(error),
        };
        match opened {
            Ok(_) if self.data.has_document(id) => FetchEnded::Here,
            Ok((_, state)) => match wait_for_the_end(state).await {
                HostState::OpenFailed(_) | HostState::StoreFailed => FetchEnded::Failed,
                HostState::Running | HostState::Ended | HostState::FileChanged => FetchEnded::LookAgain,
            },
            // Several of its files are here, of which the person chooses one as they open it (D3229).
            Err(Error::SeveralFiles) => FetchEnded::Here,
            Err(Error::FileChanging | Error::Stopping) => FetchEnded::LookAgain,
            Err(_) => FetchEnded::Failed,
        }
    }

    /// The documents of the working folder, and those that are being fetched into it: the ones this device tells its places
    /// of (D3187).
    #[must_use]
    pub fn here(&self) -> BTreeSet<DocumentId> {
        let documents = self.documents();
        let fetched = documents.iter().filter(|(_, document)| {
            let host = document.host.as_ref();
            document.fetched && host.is_some_and(|host| host.state() == HostState::Running)
        });
        fetched.map(|(&id, _)| id).chain(self.data.working().ids()).collect()
    }

    /// Told at each document host started from now on.
    #[must_use]
    pub fn starts(&self) -> watch::Receiver<()> {
        self.starts.subscribe()
    }
}

/// What opening a document that is not in the working folder does.
#[derive(Debug, Clone, Copy)]
pub(super) enum NotHere {
    /// Refuses it: [`Error::NoSuchDocument`].
    Refuse,
    /// Starts a first replica of it (D3190).
    FirstReplica,
}

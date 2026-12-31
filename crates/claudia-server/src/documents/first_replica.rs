//! First replicas (Taiga #1062, D3190, D3212): a document this device does not have, whose offer the person accepted, comes
//! from the places that have it; its document host makes its file only once its creating step came.

use std::collections::BTreeSet;

use claudia_core::storage::Store;
use tokio::sync::watch;

use super::{Documents, HostState, wait_for_the_end};
use crate::Error;
use crate::host::{OfferedAs, WindowRequest};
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
        self.fetch_offered(id, None).await
    }

    /// As [`fetch`](Self::fetch), of a document that was `offered` so: until somebody signs in, that is all it can say of itself.
    pub async fn fetch_offered(&self, id: DocumentId, offered: Option<OfferedAs>) -> FetchEnded {
        if self.data.has_document(id) {
            return FetchEnded::Here;
        }
        // Its file may have been put back since the last look.
        let opened = match self.look_before_fetching(id).await {
            Ok(()) => self.windows_channel(id, NotHere::FirstReplica(offered.as_ref())),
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

    /// The document `id` no longer comes: the document host that waits for it ends, unless it came. No device is told of it then.
    pub(crate) fn stop_fetching(&self, id: DocumentId) {
        if self.data.has_document(id) {
            return;
        }
        if let Some(host) = self
            .documents()
            .get(&id)
            .filter(|document| document.fetched)
            .and_then(|document| document.host.as_ref())
        {
            // One that ended already drops it.
            let _ = host.windows.send(WindowRequest::LeaveFile { goes_on_with: None });
        }
    }

    /// No place is left that has the document `id` (D3218): its document host waits for no other device any more. Whether that was
    /// done; not while a connection is attached to it.
    ///
    /// # Errors
    ///
    /// As [`open_as`](Self::open_as).
    pub(crate) async fn no_place_left(&self, id: DocumentId) -> Result<bool, Error> {
        let asked = self.ask(id, true, |answer| (WindowRequest::NoPlaceLeft { answer }, ()));
        Ok(asked.await?.0)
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

    /// The documents [here](Self::here) after the last look at the working folder, told when they are others than at the look
    /// before.
    pub(crate) fn here_changes(&self) -> watch::Receiver<BTreeSet<DocumentId>> {
        self.here_told.subscribe()
    }
}

/// What opening a document that is not in the working folder does.
#[derive(Debug, Clone, Copy)]
pub(super) enum NotHere<'a> {
    /// Refuses it: [`Error::NoSuchDocument`].
    Refuse,
    /// Starts a first replica of it (D3190), which was offered so, if it was.
    FirstReplica(Option<&'a OfferedAs>),
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use claudia_core::replication::{Dot, OpeningId};
    use claudia_document_file::JsonLinesStore;

    use super::*;
    use crate::program::DataFolder;

    /// As when the place it came from is removed: no other device is told of the document then.
    #[tokio::test]
    async fn a_document_that_no_longer_comes_is_not_here() {
        let folder = std::env::temp_dir().join(format!("claudia-server-stops-fetching-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let documents = Arc::new(Documents::<JsonLinesStore>::new(DataFolder::lock(&folder).unwrap()));
        let opening = OpeningId::from_random(0x99);
        let thesis = DocumentId::of_creating_step(Dot { opening, counter: 1 });
        documents.stop_fetching(thesis);
        let fetching = tokio::spawn({
            let documents = Arc::clone(&documents);
            async move { documents.fetch(thesis).await }
        });
        while documents.here().is_empty() {
            tokio::task::yield_now().await;
        }
        documents.stop_fetching(thesis);
        assert_eq!(fetching.await.unwrap(), FetchEnded::LookAgain);
        assert!(documents.here().is_empty());
        documents.stop().await;
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

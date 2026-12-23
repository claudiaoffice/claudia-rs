//! First replicas (Taiga #1062, D3190, D3191): a document this device does not have, opened by its id, comes from the
//! devices the diallers reach; its document host makes its folder only once its creating step came.

use std::time::Duration;

use claudia_core::storage::Store;

use super::Documents;
use crate::Error;
use crate::program::DocumentId;

impl<S: Store + Send + 'static> Documents<S>
where
    S::Error: Send + Sync + 'static,
{
    /// These documents, a window's hello for a document not here starting a first replica of it, whose welcome waits
    /// up to `within` for a connection to catch up (D3190): for a program that dials other devices (D3191).
    #[must_use]
    pub fn with_first_replicas(mut self, within: Duration) -> Self {
        self.first_replicas = Some(within);
        self
    }

    /// Opens the document `id`, which stays open until the program stops (D3091): when it is not here, as a first
    /// replica (D3190), whose document host makes its folder only once its creating step comes from another device
    /// that a dialler reaches, and whose windows wait as [`with_first_replicas`](Self::with_first_replicas) says, or
    /// [`FIRST_REPLICA_WITHIN`](crate::host::FIRST_REPLICA_WITHIN). A window's hello for a document not here does the
    /// same, in a program that starts first replicas.
    ///
    /// # Errors
    ///
    /// When the document is here but cannot be opened, or a write to its store failed in this run (D3093);
    /// [`Error::Stopping`] once the program stops.
    pub fn open_first_replica(&self, id: DocumentId) -> Result<(), Error> {
        self.windows_channel(id, NotHere::FirstReplica).map(|_| ())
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

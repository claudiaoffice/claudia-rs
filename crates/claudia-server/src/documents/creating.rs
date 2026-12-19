//! Creating a document (Taiga #1046): `documents` draws its id, the creating step's dot (D3110), and starts a document
//! host that makes its folder and its creating step; the window that asked is then attached as to any document.

use std::time::{SystemTime, UNIX_EPOCH};

use claudia_core::replication::{Dot, OpeningId};
use claudia_core::storage::Store;

use super::{Documents, OpenStore};
use crate::Error;
use crate::host::{AttachedWindow, DocumentHost};
use crate::program::{DataFolder, DocumentId, random};

/// How a document host opens its document.
#[derive(Debug, Clone, Copy)]
pub(super) enum HostOpening {
    /// The document is in the data folder: its file is replayed.
    Existing,
    /// The document is new: its folder is made, then its creating step, made at `time`, in whole seconds since 1970.
    Create {
        /// The document's id, drawn by `documents`.
        id: DocumentId,
        /// When it is created.
        time: u64,
    },
}

impl HostOpening {
    /// Opens the document `id` of `data`, its store opened by `open_store`, as this says.
    pub(super) fn open<S: Store>(
        self,
        data: &DataFolder,
        id: &str,
        open_store: OpenStore<S>,
    ) -> Result<DocumentHost<S>, Error>
    where
        S::Error: Send + Sync + 'static,
    {
        match self {
            Self::Existing => DocumentHost::open(data.open_document(id)?, open_store),
            Self::Create { id, time } => create(data, id, open_store, time),
        }
    }
}

/// Makes the folder of the new document `id` in `data`, opens it as any document opens (D3090), and makes its creating
/// step. When that fails, the folder just made goes again, so that no folder is left with no document in it; one the
/// call did not make is never touched.
fn create<S: Store>(
    data: &DataFolder,
    id: DocumentId,
    open_store: OpenStore<S>,
    time: u64,
) -> Result<DocumentHost<S>, Error>
where
    S::Error: Send + Sync + 'static,
{
    let folder = data.create_document(id)?;
    let path = folder.path().to_owned();
    let created = DocumentHost::open(folder, open_store).and_then(|mut host| {
        host.create(time)?;
        Ok(host)
    });
    if created.is_err() && std::fs::remove_dir_all(&path).is_err() {
        // Not the folder, which names the document (coding standards §6).
        tracing::warn!("the folder of a document that could not be created could not be removed");
    }
    created
}

impl<S: Store + Send + 'static> Documents<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Creates a new document, in a document host of its own that stays open until the program stops (D3091), and
    /// attaches a window to it: the window's `hello` with `create` (the design skeleton, §2.8). Its id is the dot of
    /// its creating step, drawn here (D3110).
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers; [`Error::Stopping`] once the program stops, also when it stops as the
    /// document is created, which then opens at the next start; when the document's folder, its store or its creating
    /// step cannot be made, which leaves nothing of it on the disk; [`Error::DocumentHostEnded`] when the document host
    /// ended before it answered, as when it panics as it creates: it is not started again, as the folder may hold no
    /// creating step (D3112).
    pub async fn create(&self) -> Result<AttachedWindow, Error> {
        let id = self.start_creating()?;
        self.attach(&id.to_string(), false).await
    }

    /// Draws a new document's id and starts the document host that creates it. Its opening is drawn here, as the
    /// creating step's dot, which names the folder, is that opening's first (D3110). Two drawings of one id would need
    /// 64 random bits to meet: the second document host would find the folder made and fail (D3074).
    fn start_creating(&self) -> Result<DocumentId, Error> {
        let opening = OpeningId::from_random(random::draw()?);
        let id = DocumentId::of_creating_step(Dot { opening, counter: 1 });
        let mut documents = self.documents();
        // Under the lock, so that `stop` waits for this document host too.
        if *self.stopping.borrow() {
            return Err(Error::Stopping);
        }
        let host = self.start(
            &id.to_string(),
            HostOpening::Create {
                id,
                time: wall_seconds(),
            },
        );
        documents.entry(id.to_string()).or_default().host = Some(host);
        Ok(id)
    }
}

/// The time now, in whole seconds of UTC since 1970, as a step keeps it (D3022); 0 for a clock set before 1970.
fn wall_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

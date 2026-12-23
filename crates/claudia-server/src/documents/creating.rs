//! Creating a document (Taiga #1046): `documents` draws its id, the creating step's dot (D3110), and starts a document
//! host that makes its folder and its creating step; the window that asked is then attached as to any document.

use std::time::{SystemTime, UNIX_EPOCH};

use claudia_core::replication::{Dot, OpeningId};
use claudia_core::storage::Store;

use super::{Documents, HostState, OpenStore};
use crate::Error;
use crate::host::{AttachedWindow, DocumentHost, HostNow, HostOutput, NewDocumentNames};
use crate::program::{DataFolder, DocumentId, random};

/// Where new documents' ids come from, and when they are created: the system's, unless a test sets its own.
#[derive(Debug, Clone, Copy)]
pub(super) struct Sources {
    /// The time now, in whole seconds since 1970.
    clock: fn() -> u64,
    /// A random number, for the opening that makes a document's creating step.
    draw: fn() -> Result<u64, Error>,
}

impl Default for Sources {
    fn default() -> Self {
        Self {
            clock: wall_seconds,
            draw: random::draw,
        }
    }
}

/// How a document host opens its document.
#[derive(Debug)]
pub(super) enum HostOpening {
    /// The document is in the data folder: its file is replayed.
    Existing,
    /// The document is new: its folder is made, then its creating step, made at `time`, in whole seconds since 1970.
    Create {
        /// The document's id, drawn by `documents`.
        id: DocumentId,
        /// When it is created.
        time: u64,
        /// The names the person gave.
        names: NewDocumentNames,
    },
    /// The document is another device's, and its creating step has come from there (Taiga #1062): its folder is made,
    /// and its replica opened empty, to take the step in.
    FirstReplica,
}

impl HostOpening {
    /// Opens the document `id` of `data`, its store opened by `open_store`, as this says, at `now`; and what
    /// recovering on opening made (D3095).
    pub(super) fn open<S: Store>(
        self,
        data: &DataFolder,
        id: DocumentId,
        open_store: OpenStore<S>,
        now: HostNow,
    ) -> Result<(DocumentHost<S>, HostOutput), Error>
    where
        S::Error: Send + Sync + 'static,
    {
        match self {
            Self::Existing => DocumentHost::open(data.open_document(id)?, data.settings(), now, open_store),
            Self::Create { id, time, names } => {
                let now = HostNow { wall_seconds: time };
                in_a_new_folder(data, id, &names.author, open_store, now, |host| {
                    host.create(time, &names.document)
                })
            }
            Self::FirstReplica => in_a_new_folder(data, id, "", open_store, now, |_| Ok(())),
        }
    }
}

/// Makes the folder of the new document `id` in `data`, its author named `author_name` there (D3098), opens it as any document opens (D3090) at `now`, and makes
/// in it what `make` makes. When that fails, the folder just made goes again, so that no folder is left with no
/// document in it; one the call did not make is never touched.
fn in_a_new_folder<S: Store>(
    data: &DataFolder,
    id: DocumentId,
    author_name: &str,
    open_store: OpenStore<S>,
    now: HostNow,
    make: impl FnOnce(&mut DocumentHost<S>) -> Result<(), Error>,
) -> Result<(DocumentHost<S>, HostOutput), Error>
where
    S::Error: Send + Sync + 'static,
{
    let folder = data.create_document(id, author_name)?;
    let path = folder.path().to_owned();
    let opened = DocumentHost::open(folder, data.settings(), now, open_store).and_then(|(mut host, output)| {
        make(&mut host)?;
        Ok((host, output))
    });
    if opened.is_err() && std::fs::remove_dir_all(&path).is_err() {
        // Not the folder, which names the document (coding standards §6).
        tracing::warn!("the folder of a document that could not be made could not be removed");
    }
    opened
}

impl<S: Store + Send + 'static> Documents<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Creates a new document with the names `names`, in a document host of its own that stays open until the program stops (D3091), and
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
    pub async fn create(&self, names: NewDocumentNames) -> Result<AttachedWindow, Error> {
        let id = self.start_creating(names)?;
        self.attach(id, false).await
    }

    /// These documents, created at the time `clock` tells, in whole seconds since 1970, as for tests: the system's
    /// clock otherwise.
    #[must_use]
    pub fn with_clock(mut self, clock: fn() -> u64) -> Self {
        self.creating.clock = clock;
        self
    }

    /// These documents, the openings that create them drawn by `draw`, as for tests: the system's random numbers
    /// otherwise.
    #[must_use]
    pub fn with_draws(mut self, draw: fn() -> Result<u64, Error>) -> Self {
        self.creating.draw = draw;
        self
    }

    /// Draws a new document's id and starts the document host that creates it. Its opening is drawn here, as the
    /// creating step's dot, which names the folder, is that opening's first (D3110). An id whose document host has not
    /// ended is drawn again (D3074); one that meets a folder on the disk only makes its document host fail at the
    /// folder, which it never touches.
    fn start_creating(&self, names: NewDocumentNames) -> Result<DocumentId, Error> {
        let mut documents = self.documents();
        // Under the lock, so that `stop` waits for this document host too.
        if *self.stopping.borrow() {
            return Err(Error::Stopping);
        }
        let id = loop {
            let opening = OpeningId::from_random((self.creating.draw)()?);
            let id = DocumentId::of_creating_step(Dot { opening, counter: 1 });
            let started = documents.get(&id).and_then(|document| document.host.as_ref());
            if started.is_none_or(|host| host.state() == HostState::Ended) {
                break id;
            }
        };
        let time = self.clock.tells((self.creating.clock)());
        self.start(&mut documents, id, HostOpening::Create { id, time, names });
        Ok(id)
    }
}

/// The time now, in whole seconds of UTC since 1970, as a step keeps it (D3022); 0 for a clock set before 1970.
fn wall_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

//! From a document to its document host (D3081): one is started when a window attaches to a document that has none,
//! and never two for one store. Each document's run id is drawn here too (D3161).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use claudia_core::replication::{Primitives, Step};
use claudia_core::storage::Store;
use claudia_document_file::JsonLinesStore;
use tokio::sync::{mpsc, oneshot, watch};

use crate::Error;
use crate::host::{
    self, AttachedWindow, CONNECTION_REQUESTS, ConnectionRequest, DocumentHost, HostRequests, WINDOW_EVENTS,
    WindowRequest,
};
use crate::program::{DataFolder, DocumentFolder, random};

/// The random number drawn for a document once per run of the program, and kept nowhere: a connection's hello carries
/// it (D3161).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RunId(u64);

impl RunId {
    /// Its 8 bytes, the most significant first, for the hello.
    #[must_use]
    pub fn to_bytes(self) -> [u8; 8] {
        self.0.to_be_bytes()
    }
}

/// How a document host opens its store, from the document's folder.
pub type OpenStore<S> = fn(&DocumentFolder) -> Result<S, Error>;

/// The open documents of the data folder, each served by its document host.
#[derive(Debug)]
pub struct Documents<S = JsonLinesStore> {
    data: Arc<DataFolder>,
    open_store: OpenStore<S>,
    /// Every document a window or a connection asked for in this run.
    known: Mutex<HashMap<String, KnownDocument>>,
}

/// What this program keeps of one document while it runs.
#[derive(Debug, Default)]
struct KnownDocument {
    /// Its run id, once drawn: never drawn again in this run, also when its document host starts again.
    run: Option<RunId>,
    /// Its document host, the last one started.
    host: Option<StartedHost>,
}

/// A document host started, and the ends of its channels the others use.
#[derive(Debug)]
struct StartedHost {
    /// The windows' channel, held weakly: the document host ends once no window, attached or attaching, holds it.
    windows: mpsc::WeakUnboundedSender<WindowRequest>,
    connections: mpsc::Sender<ConnectionRequest>,
    /// Becomes true once the document host has ended, its store closed, after a panic too.
    ended: watch::Receiver<bool>,
}

impl StartedHost {
    fn has_ended(&self) -> bool {
        *self.ended.borrow()
    }
}

/// The windows' channel of a document host, or one ending.
enum WindowsChannel {
    /// A document host that serves windows, and what says when it has ended.
    Open {
        windows: mpsc::UnboundedSender<WindowRequest>,
        ended: watch::Receiver<bool>,
    },
    /// A document host whose last window has detached, until it has ended.
    Ending(watch::Receiver<bool>),
}

/// Completes once the document host `ended` watches has ended.
async fn wait_for_the_end(mut ended: watch::Receiver<bool>) {
    // Fails only when the watcher is gone, which means the document host has ended too.
    let _ = ended.wait_for(|ended| *ended).await;
}

impl Documents {
    /// The documents of `data`, each kept in one file of JSON Lines (D3087).
    #[must_use]
    pub fn new(data: DataFolder) -> Self {
        Self::with_stores(data, |folder| {
            JsonLinesStore::open(folder.file(), folder.session()).map_err(|error| Error::Document(Box::new(error)))
        })
    }
}

impl<S: Store + Send + 'static> Documents<S>
where
    S::Error: Send + Sync + 'static,
{
    /// The documents of `data`, whose stores `open_store` opens, such as stores in memory for tests.
    #[must_use]
    pub fn with_stores(data: DataFolder, open_store: OpenStore<S>) -> Self {
        Self {
            data: Arc::new(data),
            open_store,
            known: Mutex::new(HashMap::new()),
        }
    }

    /// The data folder, locked for this program.
    #[must_use]
    pub fn data(&self) -> &DataFolder {
        &self.data
    }

    /// Attaches a window to the document `id`, starting its document host if it has none: the window is told what
    /// is there and is sent what comes next. A document host that is ending is waited for, so that its store is
    /// closed before a new one opens it.
    ///
    /// # Errors
    ///
    /// When the document cannot be opened: `id` is not a document's id, or its folder, its store or its replica
    /// cannot be opened.
    pub async fn attach_window(&self, id: &str) -> Result<AttachedWindow, Error> {
        DataFolder::check_document_id(id)?;
        loop {
            let ended = match self.windows_channel(id) {
                WindowsChannel::Open { windows, ended } => {
                    let (events, receiver) = mpsc::channel(WINDOW_EVENTS);
                    let (answer, answered) = oneshot::channel();
                    if windows.send(WindowRequest::Attach { events, answer }).is_ok()
                        && let Ok(attached) = answered.await
                    {
                        return Ok(host::attached_window(attached?, receiver, windows));
                    }
                    ended
                }
                WindowsChannel::Ending(ended) => ended,
            };
            // The document host ended before it answered: once it has closed its store, start a new one (D3091).
            wait_for_the_end(ended).await;
        }
    }

    /// The channel of the document host serving the document `id` for a connection to another device (Taiga
    /// #1059); `None` when none is running.
    #[must_use]
    pub fn connection(&self, id: &str) -> Option<ConnectionSender> {
        let documents = self.documents();
        let running = documents.get(id)?.host.as_ref()?;
        (!running.has_ended()).then(|| ConnectionSender {
            requests: running.connections.clone(),
        })
    }

    /// The run id of the document `id` (D3161): drawn the first time it is asked for in this run, the same
    /// afterwards.
    ///
    /// # Errors
    ///
    /// [`Error::NotADocumentId`] when `id` is not a document's id; when the system gives no random numbers.
    pub fn run_id(&self, id: &str) -> Result<RunId, Error> {
        DataFolder::check_document_id(id)?;
        let mut documents = self.documents();
        let document = documents.entry(id.to_owned()).or_default();
        if let Some(run) = document.run {
            return Ok(run);
        }
        let run = RunId(random::draw()?);
        document.run = Some(run);
        Ok(run)
    }

    /// The windows' channel of the document host of `id`, started if there is none; or, when its last window has
    /// detached and it is ending, what says when it has ended. Never two for one store: one is started only once
    /// the last has ended (D3091).
    fn windows_channel(&self, id: &str) -> WindowsChannel {
        let mut documents = self.documents();
        let document = documents.entry(id.to_owned()).or_default();
        // A window of a document host that panicked may still hold its channel: ended is ended.
        if let Some(running) = document.host.as_ref().filter(|running| !running.has_ended()) {
            return match running.windows.upgrade() {
                Some(windows) => WindowsChannel::Open {
                    windows,
                    ended: running.ended.clone(),
                },
                None => WindowsChannel::Ending(running.ended.clone()),
            };
        }
        let (running, windows) = self.start(id);
        let ended = running.ended.clone();
        document.host = Some(running);
        WindowsChannel::Open { windows, ended }
    }

    /// Starts a document host for `id`, and a watcher that says when it has ended; returns it with the one strong
    /// end of its windows' channel, which keeps it running while a window holds a clone of it (D3091).
    fn start(&self, id: &str) -> (StartedHost, mpsc::UnboundedSender<WindowRequest>) {
        let (windows, windows_requests) = mpsc::unbounded_channel();
        let (connections, connections_requests) = mpsc::channel(CONNECTION_REQUESTS);
        let (ended, has_ended) = watch::channel(false);
        let data = Arc::clone(&self.data);
        let open_store = self.open_store;
        let id = id.to_owned();
        let open = move || DocumentHost::open(data.open_document(&id)?, open_store);
        let requests = HostRequests {
            windows: windows_requests,
            connections: connections_requests,
        };
        let task = tokio::spawn(host::serve(open, requests));
        tokio::spawn(async move {
            // A panic stays in its document (coding standards §6): its windows' channels are closed with it, and the
            // next window to attach starts a new document host from the store. Its document is not logged.
            if task.await.is_err_and(|error| error.is_panic()) {
                tracing::error!("a document host panicked; its windows are closed");
            }
            ended.send_replace(true);
        });
        let running = StartedHost {
            windows: windows.downgrade(),
            connections,
            ended: has_ended,
        };
        (running, windows)
    }

    /// The documents, also after a thread panicked holding them: each change to them is whole.
    fn documents(&self) -> MutexGuard<'_, HashMap<String, KnownDocument>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A connection's way to its document host (Taiga #1059).
#[derive(Debug, Clone)]
pub struct ConnectionSender {
    requests: mpsc::Sender<ConnectionRequest>,
}

impl ConnectionSender {
    /// Passes `step`, from another device, to the document host, waiting while its channel is full; `false` when the
    /// document host has ended. A step passed is not yet stored: a document host that ends first drops it, and the
    /// connection catches up again (D3162).
    pub async fn receive(&self, step: Step<Primitives>) -> bool {
        self.requests.send(ConnectionRequest::Receive(step)).await.is_ok()
    }

    /// Completes once the document host has ended, its store closed.
    pub async fn closed(&self) {
        self.requests.closed().await;
    }
}

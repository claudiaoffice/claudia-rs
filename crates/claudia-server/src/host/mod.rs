//! The document host (D3081): one task per open document, the only code that touches its replica and store. Windows
//! attach to it and detach through a channel of their own; connections pass it steps through another; it sends each
//! attached window its events through a bounded channel of the window's own. It uses neither `web`, `window` nor
//! `claudia-protocol`: its events are its own, which the windows turn into protocol 4.
//!
//! The task is thin: the core, `DocumentHost`, decides, the task reads the channels and sends what it is told to.

mod connections;
mod document_host;
mod main_fingerprint;

use claudia_core::replication::{Dot, VersionVector};
use claudia_core::storage::Store;
use tokio::sync::{mpsc, oneshot, watch};

pub use connections::{
    CONNECTION_EVENTS, CatchUpPart, ConnectionEvent, ConnectionKey, FirstHaves, Have, HostEvents, PART_BYTES,
    PART_STEPS, StepRefusal,
};
pub(crate) use connections::{ConnectionChannels, ConnectionRequest};
pub use document_host::{BUFFER_SHARE_BYTES, BUFFER_SHARE_STEPS, DocumentHost, PresentAuthor, TextLock, Welcome};
pub use main_fingerprint::{
    KeyedIds, KeyedText, KeyedValue, MAIN_FINGERPRINT_VERSION, MainFingerprint, RemovalCrossing,
};

use crate::Error;
use crate::program::DocumentId;

/// How many events a window's channel holds. A window that lets more wait has fallen behind and is detached (D3081,
/// D3092).
pub const WINDOW_EVENTS: usize = 64;

/// How many requests of connections wait for the document host before a connection waits to send (D3092).
pub(crate) const CONNECTION_REQUESTS: usize = 64;

/// A window's id in its document host, given when it attaches and never given twice there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WindowId(u64);

/// What a document host sends an attached window. Attaching is answered, and a window the document host detaches
/// sees its channel close, so neither is an event; the window's text events come with Taiga #1053, from the text each
/// window is shown (the owner, 2026-12-18, the design skeleton's Q4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowEvent {
    /// Interim, until #1053 replaces it, and no text event: steps were delivered, and so stored (D3050), in this
    /// order. Nothing is to be built on it.
    StepsDeliveredInterim {
        /// The ids of the steps.
        steps: Vec<Dot>,
    },
}

/// The answer to a window that attaches: its id and what is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attached {
    /// The window's id.
    pub window: WindowId,
    /// What the replica had when the window attached: every event sent to the window comes after it.
    pub version_vector: VersionVector,
    /// What the window is told of the document as it attaches (Taiga #1046).
    pub welcome: Welcome,
}

/// What a window asks of its document host, on the windows' channel, which is served first (D3081); and the debug
/// route's one read, which changes nothing (Taiga #1049).
#[derive(Debug)]
pub(crate) enum WindowRequest {
    /// Attach a window, which is answered with what is there and then sent its events on `events`: snapshot and
    /// subscribe in one request (D3081).
    Attach {
        /// The window's channel of events.
        events: mpsc::Sender<WindowEvent>,
        /// Where the answer goes: what is there, or why the document cannot be opened.
        answer: oneshot::Sender<Result<Attached, Error>>,
    },
    /// Detach the window: it is sent nothing more, and the others go on (D3091).
    Detach(WindowId),
    /// Not a window's: tell main's fingerprint (D3100) to the debug route, which only a program started with
    /// `--debug` serves (D3101). Served among the windows, before the connections: what a connection has passed but
    /// the document host not yet taken in does not show. A document host that could not open its document never gets
    /// one, as `documents` refuses that document (D3093).
    DebugFingerprint {
        /// Where the fingerprint goes.
        answer: oneshot::Sender<MainFingerprint>,
    },
}

/// A window attached to a document host: its events come here, and dropping it detaches it.
#[derive(Debug)]
pub struct AttachedWindow {
    window: WindowId,
    document: DocumentId,
    version_vector: VersionVector,
    welcome: Welcome,
    events: mpsc::Receiver<WindowEvent>,
    requests: mpsc::UnboundedSender<WindowRequest>,
}

impl AttachedWindow {
    /// The window's id in its document host.
    #[must_use]
    pub fn id(&self) -> WindowId {
        self.window
    }

    /// The id of the document the window is attached to (D3110).
    #[must_use]
    pub fn document(&self) -> DocumentId {
        self.document
    }

    /// What the replica had when the window attached: every event that comes after it is sent to the window.
    #[must_use]
    pub fn version_vector(&self) -> &VersionVector {
        &self.version_vector
    }

    /// What the window was told of the document as it attached (Taiga #1046).
    #[must_use]
    pub fn welcome(&self) -> &Welcome {
        &self.welcome
    }

    /// The next event, once it comes; `None` when the document host has detached the window, as it fell behind, or
    /// has ended, a panic included. The window is then closed.
    pub async fn next_event(&mut self) -> Option<WindowEvent> {
        self.events.recv().await
    }
}

impl Drop for AttachedWindow {
    fn drop(&mut self) {
        // Unbounded, so that no detach is lost (D3092); fails only when the document host has ended.
        let _ = self.requests.send(WindowRequest::Detach(self.window));
    }
}

/// The document host's end of its channels.
#[derive(Debug)]
pub(crate) struct HostRequests {
    /// The windows' requests.
    pub(crate) windows: mpsc::UnboundedReceiver<WindowRequest>,
    /// The connections' requests.
    pub(crate) connections: mpsc::Receiver<ConnectionRequest>,
    /// Set when the program stops, or gone with the program's documents: the document host closes (D3091).
    pub(crate) stopping: watch::Receiver<bool>,
}

/// The window's side of an attachment to the document `document`, made when its answer comes.
pub(crate) fn attached_window(
    attached: Attached,
    document: DocumentId,
    events: mpsc::Receiver<WindowEvent>,
    requests: mpsc::UnboundedSender<WindowRequest>,
) -> AttachedWindow {
    AttachedWindow {
        window: attached.window,
        document,
        version_vector: attached.version_vector,
        welcome: attached.welcome,
        events,
        requests,
    }
}

/// How a document host ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HostEnd {
    /// The program stopped: the document may be opened again.
    Closed,
    /// The document could not be opened, for the reason given: it stays refused until the program restarts (D3093).
    OpenFailed(String),
    /// A write to its store failed: the document stays closed until the program restarts (D3093).
    StoreFailed,
}

/// Runs a document host: opens its core with `open`, serves the windows' requests before the connections', and
/// stays open, with or without windows, until the program stops (D3091), or until a write to its store fails
/// (D3093). It closes the core before its channels, so
/// that a sender that sees the channels closed knows the store is closed. It opens the core on a blocking thread.
/// When the core cannot be opened, it ends at
/// once with the reason, and every request sent to it is dropped with its channels.
pub(crate) async fn serve<S: Store + Send + 'static>(
    open: impl FnOnce() -> Result<DocumentHost<S>, Error> + Send + 'static,
    mut requests: HostRequests,
) -> HostEnd
where
    S::Error: Send + Sync + 'static,
{
    // Opening reads the whole file, and may compact it: on a thread for blocking work, so that it holds up no other
    // document (coding standards §14). A panic there is this document host's, as one in it would be.
    let opened = match tokio::task::spawn_blocking(open).await {
        Ok(opened) => opened,
        Err(error) => std::panic::resume_unwind(error.into_panic()),
    };
    let host = match opened {
        Ok(host) => host,
        Err(error) => {
            // Not the error itself, which names the document's file (§6).
            tracing::warn!("a document could not be opened");
            return HostEnd::OpenFailed(error.to_string());
        }
    };
    let mut task = HostTask {
        host,
        windows: std::collections::BTreeMap::new(),
        connections: ConnectionChannels::default(),
    };
    loop {
        tokio::select! {
            biased;
            // Fails when the program's documents are gone, which stops the document host as well.
            _ = requests.stopping.wait_for(|stopping| *stopping) => break,
            Some(request) = requests.windows.recv() => task.serve_window(request),
            // A frame of steps is taken in one by one, windows served between (D3162).
            () = std::future::ready(()), if task.connections.has_incoming() => task.take_one_step(),
            Some(request) = requests.connections.recv() => task.serve_connection(request),
        }
        if task.host.store_failed() {
            break;
        }
        // Others' turn after each request or step: the windows' and connections' tasks drain their channels, which a
        // burst of steps delivered one after the other would otherwise fill, dropping them as fallen behind (D3081).
        tokio::task::yield_now().await;
    }
    let end = if task.host.store_failed() {
        HostEnd::StoreFailed
    } else {
        HostEnd::Closed
    };
    task.host.close();
    // Closed after the core, so that a connection that sees its channel closed knows the store is closed.
    drop(requests);
    end
}

/// A running document host: its core, each attached window's channel of events, and the connections' (Taiga #1059).
struct HostTask<S> {
    host: DocumentHost<S>,
    windows: std::collections::BTreeMap<WindowId, mpsc::Sender<WindowEvent>>,
    connections: ConnectionChannels,
}

impl<S: Store> HostTask<S>
where
    S::Error: Send + Sync + 'static,
{
    fn serve_window(&mut self, request: WindowRequest) {
        match request {
            WindowRequest::Attach { events, answer } => {
                let attached = self.host.attach();
                self.windows.insert(attached.window, events);
                // A window that stopped waiting has dropped its channel of events: the first event detaches it.
                let _ = answer.send(Ok(attached));
            }
            WindowRequest::Detach(window) => self.detach(window),
            WindowRequest::DebugFingerprint { answer } => {
                // The debug route stopped waiting: nothing to do.
                let _ = answer.send(self.host.main_fingerprint());
            }
        }
    }

    fn serve_connection(&mut self, request: ConnectionRequest) {
        let events = self.connections.serve(&mut self.host, request);
        self.send(events);
    }

    fn take_one_step(&mut self) {
        let events = self.connections.take_one_step(&mut self.host);
        self.send(events);
    }

    /// Sends each event to its window without waiting; a window whose channel is full has fallen behind, and one
    /// whose channel is closed is gone: either is detached (D3081).
    fn send(&mut self, events: Vec<(WindowId, WindowEvent)>) {
        for (window, event) in events {
            let sent = self
                .windows
                .get(&window)
                .is_some_and(|channel| channel.try_send(event).is_ok());
            if !sent {
                self.detach(window);
            }
        }
    }

    /// Detaches `window`; dropping its channel closes it, once the window has read what is in it.
    fn detach(&mut self, window: WindowId) {
        self.windows.remove(&window);
        self.host.detach(window);
    }
}

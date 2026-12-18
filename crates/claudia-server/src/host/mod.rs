//! The document host (D3081): one task per open document, the only code that touches its replica and store. Windows
//! attach to it and detach through a channel of their own; connections pass it steps through another; it sends each
//! attached window its events through a bounded channel of the window's own. It uses neither `web`, `window` nor
//! `claudia-protocol`: its events are its own, which the windows turn into protocol 4.
//!
//! The task is thin: the core, `DocumentHost`, decides, the task reads the channels and sends what it is told to.

mod document_host;

use claudia_core::replication::{Dot, Primitives, Step, VersionVector};
use claudia_core::storage::Store;
use tokio::sync::{mpsc, oneshot};

pub use document_host::DocumentHost;

use crate::Error;

/// How many events a window's channel holds. A window that lets more wait has fallen behind and is detached (D3081,
/// D3092).
pub const WINDOW_EVENTS: usize = 64;

/// How many requests of connections wait for the document host before a connection waits to send (D3092).
pub(crate) const CONNECTION_REQUESTS: usize = 64;

/// A window's id in its document host, given when it attaches and never given twice there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WindowId(u64);

/// What a document host sends an attached window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowEvent {
    /// Steps were delivered, and so stored (D3050), in this order. Text events (Taiga #1053) take its place.
    Delivered {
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
}

/// What a window asks of its document host, on the windows' channel, which is served first (D3081).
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
    /// Detach the window: it is sent nothing more. The document host ends once no window holds this channel (D3091).
    Detach(WindowId),
}

/// What a connection to another device asks of a document host (Taiga #1059), on the connections' channel.
#[derive(Debug)]
pub(crate) enum ConnectionRequest {
    /// Take in a step from the other device.
    Receive(Step<Primitives>),
}

/// A window attached to a document host: its events come here, and dropping it detaches it.
#[derive(Debug)]
pub struct AttachedWindow {
    window: WindowId,
    version_vector: VersionVector,
    events: mpsc::Receiver<WindowEvent>,
    requests: mpsc::UnboundedSender<WindowRequest>,
}

impl AttachedWindow {
    /// The window's id in its document host.
    #[must_use]
    pub fn id(&self) -> WindowId {
        self.window
    }

    /// What the replica had when the window attached: every event that comes after it is sent to the window.
    #[must_use]
    pub fn version_vector(&self) -> &VersionVector {
        &self.version_vector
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
}

/// The window's side of an attachment, made when its answer comes.
pub(crate) fn attached_window(
    attached: Attached,
    events: mpsc::Receiver<WindowEvent>,
    requests: mpsc::UnboundedSender<WindowRequest>,
) -> AttachedWindow {
    AttachedWindow {
        window: attached.window,
        version_vector: attached.version_vector,
        events,
        requests,
    }
}

/// Runs a document host: opens its core with `open`, serves the windows' requests before the connections', and
/// ends when no window holds the windows' channel any more, closing the core before its channels, so that its store
/// is closed once a sender sees the channels closed. When the core cannot be opened, the first window to attach is
/// told why, and the others try again.
pub(crate) async fn serve<S: Store>(open: impl FnOnce() -> Result<DocumentHost<S>, Error>, mut requests: HostRequests)
where
    S::Error: Send + Sync + 'static,
{
    let host = match open() {
        Ok(host) => host,
        Err(error) => {
            refuse(&mut requests.windows, error).await;
            return;
        }
    };
    let mut task = HostTask {
        host,
        windows: std::collections::BTreeMap::new(),
    };
    loop {
        tokio::select! {
            biased;
            request = requests.windows.recv() => match request {
                Some(request) => task.serve_window(request),
                // No window holds the channel any more: every one has detached, and none is attaching (D3091).
                None => break,
            },
            Some(request) = requests.connections.recv() => task.serve_connection(request),
        }
    }
    task.host.close();
    // Closed after the core, so that a connection that sees its channel closed knows the store is closed.
    drop(requests);
}

/// Answers the first window waiting to attach with `error`.
async fn refuse(windows: &mut mpsc::UnboundedReceiver<WindowRequest>, error: Error) {
    if let Some(WindowRequest::Attach { answer, .. }) = windows.recv().await {
        // A window that stopped waiting needs no answer.
        let _ = answer.send(Err(error));
    }
}

/// A running document host: its core, and each attached window's channel of events.
struct HostTask<S> {
    host: DocumentHost<S>,
    windows: std::collections::BTreeMap<WindowId, mpsc::Sender<WindowEvent>>,
}

impl<S: Store> HostTask<S>
where
    S::Error: Send + Sync + 'static,
{
    fn serve_window(&mut self, request: WindowRequest) {
        match request {
            WindowRequest::Attach { events, answer } => {
                let attached = self.host.attach();
                let window = attached.window;
                if answer.send(Ok(attached)).is_ok() {
                    self.windows.insert(window, events);
                } else {
                    // The window stopped waiting: nobody would ever detach it.
                    self.host.detach(window);
                }
            }
            WindowRequest::Detach(window) => self.detach(window),
        }
    }

    fn serve_connection(&mut self, request: ConnectionRequest) {
        match request {
            ConnectionRequest::Receive(step) => {
                let events = self.host.receive(step);
                self.send(events);
            }
        }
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

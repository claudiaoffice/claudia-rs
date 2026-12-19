//! The document host (D3081): one task per open document, the only code that touches its replica and store. Windows
//! attach to it and detach through a channel of their own; connections pass it steps through another; it sends each
//! attached window its events through a bounded channel of the window's own. It uses neither `web`, `window` nor
//! `claudia-protocol`: its events are its own, which the windows turn into protocol 4.
//!
//! The task is thin: the core, `DocumentHost`, decides, the task reads the channels and sends what it is told to.

mod attached_window;
mod document_host;
mod main_fingerprint;
mod window_event;

use claudia_core::replication::VersionVector;
use claudia_core::storage::{SealedStep, Store};
use tokio::sync::{mpsc, oneshot, watch};

pub use document_host::{
    DocumentHost, EditDone, EditRefusal, Holder, HostClosed, HostNow, HostOutput, MadeHere, PresentAuthor,
    ProvisionalId, ProvisionalName, ShownChunk, ShownParagraph, ShownText, ShownTextOperation, TextEdit, TextLock,
    Welcome, WindowCharId,
};
pub use main_fingerprint::{
    KeyedIds, KeyedText, KeyedValue, MAIN_FINGERPRINT_VERSION, MainFingerprint, RemovalCrossing,
};
pub use window_event::{RequestToken, WindowEvent, WindowGone};

pub(crate) use attached_window::{WindowChannels, WindowEnds, window_channels};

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

impl WindowId {
    /// Its number, counted from 0 in its document host.
    #[must_use]
    pub fn number(self) -> u64 {
        self.0
    }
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
        /// The window's channel of events, and where it is told why it was let go.
        channels: WindowChannels,
        /// Where the answer goes: what is there, or why the document cannot be opened.
        answer: oneshot::Sender<Result<Attached, Error>>,
    },
    /// Detach the window: it is sent nothing more, its live session ends, and the others go on (D3091, D3120).
    Detach(WindowId),
    /// Make the window's edit (protocol 4's `replace_text`, D3120): answered once saved, after its events.
    ReplaceText {
        /// The window that edits.
        window: WindowId,
        /// The window's request, echoed as the cause of the text event it makes (D3011).
        token: RequestToken,
        /// The edit.
        edit: TextEdit,
        /// Where the answer goes.
        answer: oneshot::Sender<Result<EditDone, EditRefusal>>,
    },
    /// The window's caret is right after `at`, or at the head of the text (protocol 4's `look`): out of the live
    /// session it types in, the session ends (D3028).
    Look {
        /// The window.
        window: WindowId,
        /// The character its caret is after.
        at: Option<WindowCharId>,
    },
    /// The text `window` is shown, from now on what it holds (protocol 4's `paragraphs` and `snapshot`): the window's
    /// live session ends first, so that the text names no provisional id (D3120).
    ShownTextNow {
        /// The window.
        window: WindowId,
        /// Where the text goes.
        answer: oneshot::Sender<ShownText>,
    },
    /// What the replica has now: the `version` of protocol 4's answers (Taiga #1042).
    VersionVectorNow {
        /// Where the version vector goes.
        answer: oneshot::Sender<VersionVector>,
    },
    /// The window's selection, from one character to another, or none, as protocol 4's `presence` tells it: kept for
    /// what its author's other windows and peers are shown (Taiga #1047, #1061).
    Select {
        /// The window.
        window: WindowId,
        /// The two ends of the selection, as the window named them.
        selection: Option<(WindowCharId, WindowCharId)>,
    },
    /// Not a window's: tell main's fingerprint (D3100) to the debug route, which only a program started with
    /// `--debug` serves (D3101). Served among the windows, before the connections: what a connection has passed but
    /// the document host not yet taken in does not show. A document host that could not open its document never gets
    /// one, as `documents` refuses that document (D3093).
    DebugFingerprint {
        /// Where the fingerprint goes.
        answer: oneshot::Sender<MainFingerprint>,
    },
}

/// What a connection to another device asks of a document host (Taiga #1059), on the connections' channel.
#[derive(Debug)]
pub(crate) enum ConnectionRequest {
    /// Take in a step from the other device, sealed as it came: the document host unseals it (D3160).
    Receive(SealedStep),
}

/// A window attached to a document host: its events come here, and dropping it detaches it.
#[derive(Debug)]
pub struct AttachedWindow {
    window: WindowId,
    document: DocumentId,
    version_vector: VersionVector,
    welcome: Welcome,
    events: mpsc::Receiver<WindowEvent>,
    gone: oneshot::Receiver<WindowGone>,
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

    /// Makes `edit` (protocol 4's `replace_text`) for the window's request `token`, and returns the answer once the
    /// document host has saved it; its events come first, the text event with `token` as its cause.
    ///
    /// # Errors
    ///
    /// Why the edit was refused; [`EditRefusal::DocumentClosing`] when the document host has ended.
    /// The request is sent at once; the answer it returns borrows nothing, so that the window reads its events while
    /// it waits (Taiga #1042).
    pub fn replace_text(
        &self,
        token: RequestToken,
        edit: TextEdit,
    ) -> impl Future<Output = Result<EditDone, EditRefusal>> + Send + use<> {
        let (answer, answered) = oneshot::channel();
        let request = WindowRequest::ReplaceText {
            window: self.window,
            token,
            edit,
            answer,
        };
        // A document host that has ended has dropped the request, and with it the answer's sender.
        let _ = self.requests.send(request);
        async move { answered.await.unwrap_or(Err(EditRefusal::DocumentClosing)) }
    }

    /// The text the window is shown now, its live session ended first (protocol 4's `paragraphs`); `None` when the
    /// document host has ended. Sent at once, the answer borrowing nothing, as for
    /// [`replace_text`](Self::replace_text).
    pub fn shown_text(&self) -> impl Future<Output = Option<ShownText>> + Send + use<> {
        let (answer, answered) = oneshot::channel();
        let request = WindowRequest::ShownTextNow {
            window: self.window,
            answer,
        };
        let _ = self.requests.send(request);
        async move { answered.await.ok() }
    }

    /// Tells the document host that the window's caret is right after `at`, or at the head of the text (protocol 4's
    /// `look`). Nothing is answered; a document host that has ended is told nothing.
    pub fn look(&self, at: Option<WindowCharId>) {
        let _ = self.requests.send(WindowRequest::Look {
            window: self.window,
            at,
        });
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
    (events, gone): WindowEnds,
    requests: mpsc::UnboundedSender<WindowRequest>,
) -> AttachedWindow {
    AttachedWindow {
        window: attached.window,
        document,
        version_vector: attached.version_vector,
        welcome: attached.welcome,
        events,
        gone,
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
    };
    loop {
        let deadline = task.host.deadline();
        tokio::select! {
            biased;
            // Fails when the program's documents are gone, which stops the document host as well.
            _ = requests.stopping.wait_for(|stopping| *stopping) => break,
            Some(request) = requests.windows.recv() => task.serve_window(request),
            Some(request) = requests.connections.recv() => task.serve_connection(request),
            () = wake_at(deadline) => {
                let output = task.host.tick(now());
                task.send(output);
            }
        }
        if task.host.store_failed() {
            break;
        }
    }
    // Closing ends the live session, which writes: a failure then closes the document as any other (D3093), and what
    // it made goes where all else made here goes.
    let HostTask { host, windows } = task;
    let closed = host.close(now());
    made_here(closed.output.made);
    // Each window is told why before its channel of events closes; after a panic, unwinding tells none of them, which
    // they take for a document host that ended (Taiga #1042).
    let why = if closed.store_failed {
        WindowGone::Refused
    } else {
        WindowGone::Stopping
    };
    for channels in windows.into_values() {
        channels.let_go(why);
    }
    let end = if closed.store_failed {
        HostEnd::StoreFailed
    } else {
        HostEnd::Closed
    };
    // Closed after the core, so that a connection that sees its channel closed knows the store is closed.
    drop(requests);
    end
}

/// A running document host: its core, and each attached window's channel of events.
struct HostTask<S> {
    host: DocumentHost<S>,
    windows: std::collections::BTreeMap<WindowId, WindowChannels>,
}

impl<S: Store> HostTask<S>
where
    S::Error: Send + Sync + 'static,
{
    fn serve_window(&mut self, request: WindowRequest) {
        match request {
            WindowRequest::Attach { channels, answer } => {
                let attached = self.host.attach();
                self.windows.insert(attached.window, channels);
                // A window that stopped waiting has dropped its channel of events: the first event detaches it.
                let _ = answer.send(Ok(attached));
            }
            WindowRequest::Detach(window) => self.detach(window),
            WindowRequest::ReplaceText {
                window,
                token,
                edit,
                answer,
            } => {
                let (done, output) = self.host.replace_text(window, token, edit, now());
                // Events before the answer (D3005): `named` reaches the window before the caret it renames.
                self.send(output);
                // A window that stopped waiting is gone: its detach follows.
                let _ = answer.send(done);
            }
            WindowRequest::Look { window, at } => {
                let output = self.host.look(window, at, now());
                self.send(output);
            }
            WindowRequest::ShownTextNow { window, answer } => {
                let (text, output) = self.host.shown_text_now(window, now());
                self.send(output);
                // A window detached already is answered nothing: dropping the answer tells it so. One that stopped
                // waiting is gone: its detach follows.
                if let Some(text) = text {
                    let _ = answer.send(text);
                }
            }
            WindowRequest::VersionVectorNow { answer } => {
                // A window that stopped waiting is gone: its detach follows.
                let _ = answer.send(self.host.version_vector().clone());
            }
            WindowRequest::Select { window, selection } => self.host.select(window, selection),
            WindowRequest::DebugFingerprint { answer } => {
                // The debug route stopped waiting: nothing to do.
                let _ = answer.send(self.host.main_fingerprint());
            }
        }
    }

    fn serve_connection(&mut self, request: ConnectionRequest) {
        match request {
            ConnectionRequest::Receive(step) => {
                let output = self.host.receive(&step);
                self.send(output);
            }
        }
        // What came may have delivered a claim that waited for it, and made the live session's claim lose (D3102).
        let settled = self.host.settle(now());
        self.send(settled);
    }

    /// Sends what `output` holds: each event to its window, and what the device made to [`made_here`].
    fn send(&mut self, output: HostOutput) {
        made_here(self.deliver(output));
    }

    /// Sends each event of `output` to its window without waiting; a window whose channel is full has fallen behind,
    /// and one whose channel is closed is gone: either is detached (D3081), which may end its live session. Returns
    /// everything the device made, `output`'s and what those detaches made, in the order made.
    fn deliver(&mut self, output: HostOutput) -> Vec<MadeHere> {
        let mut made = output.made;
        let mut events = output.windows;
        while !events.is_empty() {
            let mut gone = Vec::new();
            for (window, event) in events {
                let sent = self.windows.get(&window).map(|channels| channels.send(event));
                if let Some(Err(())) = sent {
                    gone.push(window);
                }
            }
            // Detaching ends a live session, whose events go out in turn.
            events = Vec::new();
            for window in gone {
                let detached = self.detach_window(window, Some(WindowGone::FellBehind));
                events.extend(detached.windows);
                made.extend(detached.made);
            }
        }
        made
    }

    /// Detaches `window`, and sends what that made.
    fn detach(&mut self, window: WindowId) {
        let output = self.detach_window(window, None);
        self.send(output);
    }

    /// Detaches `window`; dropping its channel closes it, once the window has read what is in it. A window detached
    /// already makes nothing.
    fn detach_window(&mut self, window: WindowId, why: Option<WindowGone>) -> HostOutput {
        let Some(channels) = self.windows.remove(&window) else {
            return HostOutput::default();
        };
        if let Some(why) = why {
            channels.let_go(why);
        }
        self.host.detach(window, now())
    }
}

/// Made here: the one place where what this device made, each item stored before it was delivered (D3050), leaves the
/// document host for the connections, in the order made. Taiga #1059: its steps go to every connection here, sealed
/// (`DocumentHost::to_connections` with no connection they came from), with a test that a lock session's result
/// reaches a connection. Taiga #1060: its lock entries, the same way. Until then they reach no connection.
fn made_here(made: Vec<MadeHere>) {
    drop(made);
}

/// The time now, for the document host's core, which reads no clock (D3081).
fn now() -> HostNow {
    let since_epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    HostNow {
        wall_seconds: since_epoch.as_secs(),
    }
}

/// Waits until `deadline`, or a second at most, so that a clock set back holds up no session for longer; for ever
/// without one.
async fn wake_at(deadline: Option<HostNow>) {
    let Some(deadline) = deadline else {
        return std::future::pending().await;
    };
    let seconds = deadline.wall_seconds.saturating_sub(now().wall_seconds).min(1);
    tokio::time::sleep(std::time::Duration::from_secs(seconds)).await;
}

#[cfg(test)]
mod tests;

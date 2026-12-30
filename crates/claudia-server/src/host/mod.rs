//! The document host (D3081): one task per open document, the only code that touches its replica and store. Windows
//! attach to it and detach through a channel of their own; connections pass it steps through another; it sends each
//! attached window its events through a bounded channel of the window's own. It uses neither `web`, `window` nor
//! `claudia-protocol`: its events are its own, which the windows turn into protocol 4.
//!
//! The task is thin: the core, `DocumentHost`, decides, the task reads the channels and sends what it is told to.

mod attached_window;
mod connections;
mod document_host;
mod first_replica;
mod main_fingerprint;
mod peer_bodies;
mod people;
mod presence_outbox;
mod wall_clock;
mod window_event;

use claudia_composes::ExchangeText;
use claudia_core::replication::VersionVector;
use claudia_core::storage::{KeptPeople, PeopleRecordId, Store};
use claudia_document_file::FileState;
use claudia_exchange::PageSetup;
use tokio::sync::{mpsc, oneshot, watch};

pub use connections::{
    CONNECTION_EVENTS, CatchUpPart, ConnectionEvent, ConnectionKey, FirstHaves, Have, LockEntries, PART_BYTES,
    PART_STEPS, StepRefusal, ToPeer,
};
pub(crate) use connections::{ConnectionChannels, ConnectionRequest, PresenceRequest};
pub use document_host::{
    AttachedConnections, BUFFER_SHARE_BYTES, BUFFER_SHARE_STEPS, DocumentHost, DocumentOverview, EditDone, EditRefusal,
    HeldBy, HeldWords, HistoryLine, Holder, HostClosed, HostNow, HostOutput, Invitee, LineDescription, ListedPerson,
    MadeHere, MadeInvitation, OfferedAs, PRESENCE_KEPT, PRESENCE_OPENINGS, PRESENCE_RESENT, PREVIEWS_WAITING,
    PeerPerson, PeerWindow, PlaceWindow, PresentAuthor, ProvisionalId, ProvisionalName, Sealing, ShownChunk,
    ShownDocument, ShownParagraph, ShownText, ShownTextOperation, SlotHolder, TextEdit, TextLock, Welcome,
    WindowCharId, WindowPlace,
};
pub use first_replica::FIRST_REPLICA_WITHIN;
pub(crate) use first_replica::serve_first_replica;
pub use main_fingerprint::{
    KeyedIds, KeyedText, KeyedValue, MAIN_FINGERPRINT_VERSION, MainFingerprint, RemovalCrossing,
};
pub use peer_bodies::{
    BODY_FORMAT, BODY_LIMIT, PeerWindowPlace, PresenceBody, PresenceBranch, PresenceCaret, PreviewBody, ReadBody,
    SEALED_BODY_LIMIT, author_colour,
};
pub use people::{KEY_SLOTS_LIMIT, PEOPLE_RECORDS_LIMIT, PeopleBytes, PeopleHave};
pub use presence_outbox::{PeerPlace, PresenceOutbox};
pub use wall_clock::WallClock;
pub use window_event::{
    KnownBranches, OtherWrote, PreviewId, RequestToken, TypingPreview, Typist, WindowEvent, WindowGone,
};

pub use attached_window::PeopleRequests;
pub(crate) use attached_window::{WindowChannels, attached_window, window_channels};
pub(crate) use document_host::read_overview;

use crate::Error;
use crate::program::DocumentId;

/// How many events a window's channel holds. A window that lets more wait has fallen behind and is detached (D3081,
/// D3092). A step sends up to two, its text and its line in the history, so this is room for 64 steps (D3119).
pub const WINDOW_EVENTS: usize = 128;

/// How many requests of connections wait for the document host before a connection waits to send (D3092).
pub(crate) const CONNECTION_REQUESTS: usize = 64;

/// How many presences and previews that came wait for the document host before a connection waits to hand it more
/// (Taiga #1061).
pub(crate) const PRESENCE_REQUESTS: usize = 64;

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
    /// Tell the people records and key slots here, for who wants to sign in: which user a name and a password are is not the
    /// document host's to find out.
    People {
        /// Where they go, or why the document cannot be opened.
        answer: oneshot::Sender<Result<KeptPeople, Error>>,
    },
    /// Attach a window of `user`, who is signed in with it if nobody is yet (D3188). It is answered with what is there and then
    /// sent its events on `events`: snapshot and subscribe in one request (D3081).
    Attach {
        /// Whose window it is.
        user: SlotHolder,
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
    /// The page of the document (protocol 4's `page`): nothing changes by asking.
    Page {
        /// The window.
        window: WindowId,
        /// Where it goes.
        answer: oneshot::Sender<PageSetup>,
    },
    /// Make the page of the document another (protocol 4's `set_page`): answered once stored, after its events.
    SetPage {
        /// The window that asks.
        window: WindowId,
        /// The window's request, echoed as the cause of the line in the history (D3011).
        token: RequestToken,
        /// The page.
        page: PageSetup,
        /// Where the answer goes.
        answer: oneshot::Sender<Result<(), EditRefusal>>,
    },
    /// The document as `window` shows it (protocol 4's `snapshot`): nothing changes by asking.
    ShownDocument {
        /// The window.
        window: WindowId,
        /// Where it goes.
        answer: oneshot::Sender<ShownDocument>,
    },
    /// The text `window` shows, for an export: nothing changes by asking (E18.10).
    TextToExport {
        /// The window.
        window: WindowId,
        /// Where the text goes.
        answer: oneshot::Sender<ExchangeText>,
    },
    /// The branches a window lists (protocol 4's `branches`, Taiga #1063).
    Branches {
        /// The window.
        window: WindowId,
        /// Where they go.
        answer: oneshot::Sender<KnownBranches>,
    },
    /// The users of the document and who is invited, for the Share window (protocol 4's `roster`).
    ListedPeople {
        /// The window.
        window: WindowId,
        /// Where they go.
        answer: oneshot::Sender<Vec<ListedPerson>>,
    },
    /// Whether an owner may invite somebody now, before a code is made for them (D3195).
    MayInvite {
        /// The window.
        window: WindowId,
        /// Whom.
        invitee: Invitee,
        /// Where the answer goes: the name their code goes with and the document's first people record.
        answer: oneshot::Sender<Result<(String, PeopleRecordId), Error>>,
    },
    /// Invite somebody: answered once it is stored.
    Invite {
        /// The window.
        window: WindowId,
        /// Whom.
        invitee: Invitee,
        /// What the invitation is made of.
        made: MadeInvitation,
        /// Where the answer goes.
        answer: oneshot::Sender<Result<(), Error>>,
    },
    /// Not a window's: somebody came in with a one-time code. Answered once it is stored.
    CameIn {
        /// Their key slot.
        key_slot: Vec<u8>,
        /// The lines that give them the keys the code opened.
        epoch_keys: Vec<Vec<u8>>,
        /// The people record that says so.
        record: Vec<u8>,
        /// Where the answer goes.
        answer: oneshot::Sender<Result<(), Error>>,
    },
    /// The newest lines of the history (protocol 4's `log`, D3119).
    HistoryLines {
        /// The window.
        window: WindowId,
        /// How many at most.
        limit: usize,
        /// Where they go.
        answer: oneshot::Sender<Vec<HistoryLine>>,
    },
    /// What the replica has now: the `version` of protocol 4's answers (Taiga #1042).
    VersionVectorNow {
        /// The window.
        window: WindowId,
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
    /// Not a window's: tell what the front page's list says of the document (D3099).
    Overview {
        /// Where it goes.
        answer: oneshot::Sender<DocumentOverview>,
    },
    /// Not a window's: the document's file may have been changed, moved or taken away by somebody else (D3225). Answered
    /// when it is at `file`, as this document host left it; otherwise the document host ends, the answer dropped.
    CheckFile {
        /// Where the document's file is now; `None` when it is gone.
        file: Option<std::path::PathBuf>,
        /// Where the answer goes.
        answer: oneshot::Sender<()>,
    },
    /// Not a window's: the document host is no longer to work on the file it has, though that may be just as it left it: it
    /// ends (D3229). So does one that waits for a first replica.
    LeaveFile {
        /// The file the document goes on with; `None` while the person has yet to choose one of several.
        goes_on_with: Option<std::path::PathBuf>,
    },
    /// Not a window's: no place is left that has the document (D3218).
    NoPlaceLeft {
        /// Where it goes whether that was done: not while a connection is attached.
        answer: oneshot::Sender<Result<bool, Error>>,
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

impl WindowRequest {
    /// The window that asks; `None` for a request that is no attached window's.
    fn window(&self) -> Option<WindowId> {
        match self {
            Self::Detach(window)
            | Self::ReplaceText { window, .. }
            | Self::Look { window, .. }
            | Self::ShownTextNow { window, .. }
            | Self::TextToExport { window, .. }
            | Self::Page { window, .. }
            | Self::SetPage { window, .. }
            | Self::ShownDocument { window, .. }
            | Self::Branches { window, .. }
            | Self::ListedPeople { window, .. }
            | Self::MayInvite { window, .. }
            | Self::Invite { window, .. }
            | Self::HistoryLines { window, .. }
            | Self::VersionVectorNow { window, .. }
            | Self::Select { window, .. } => Some(*window),
            Self::People { .. }
            | Self::Attach { .. }
            | Self::CameIn { .. }
            | Self::Overview { .. }
            | Self::CheckFile { .. }
            | Self::LeaveFile { .. }
            | Self::NoPlaceLeft { .. }
            | Self::DebugFingerprint { .. } => None,
        }
    }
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
    /// The name of who is signed in, under which the window is shown the presence of their other windows (D3107).
    author_name: std::sync::Arc<str>,
}

impl AttachedWindow {
    /// The name of who is signed in, as the document's people records have it.
    #[must_use]
    pub(crate) fn author_name(&self) -> std::sync::Arc<str> {
        std::sync::Arc::clone(&self.author_name)
    }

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
    /// The connections' presence and previews, served after the windows and before the connections (D3162).
    pub(crate) presence: mpsc::Receiver<PresenceRequest>,
    /// Set when the program stops, or gone with the program's documents: the document host closes (D3091).
    pub(crate) stopping: watch::Receiver<bool>,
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
    /// Somebody else changed, moved or took away its file, in which nothing was written since: the document may be opened
    /// again from what is there (D3225).
    FileChanged,
}

/// A document host just opened, and what somebody signing in at once made, as when a document is created; nothing for one that
/// is locked.
pub(crate) type OpenedHost<S> = (DocumentHost<S>, HostOutput);

/// Runs a document host: opens its core with `open`, serves the windows' requests first, then the connections'
/// presence and previews, then the connections' other requests (D3162), and stays open, with or without windows, until
/// the program stops (D3091), or until a write to its store fails (D3093) or its file is changed by others (D3225). It closes the core before its channels, so
/// that a sender that sees the channels closed knows the store is closed. It opens the core on a blocking thread. When
/// the core cannot be opened, it ends at once with the reason, and every request sent to it is dropped with its
/// channels.
pub(crate) async fn serve<S: Store + Send + 'static>(
    open: impl FnOnce() -> Result<OpenedHost<S>, Error> + Send + 'static,
    mut requests: HostRequests,
    clock: WallClock,
) -> HostEnd
where
    S::Error: Send + Sync + 'static,
{
    let task = match open_core(open, clock).await {
        Ok(task) => task,
        Err(end) => return end,
    };
    let task = serve_until_stopped(task, &mut requests).await;
    close(task, requests)
}

/// What `work` gives, done on a thread for blocking work. A panic there is this document host's, as one in it would be.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    match tokio::task::spawn_blocking(work).await {
        Ok(done) => done,
        Err(error) => std::panic::resume_unwind(error.into_panic()),
    }
}

/// Opens a document host's core with `open`, on a thread for blocking work, and sends what that made; the core
/// is told the time from `clock` from then on. How the document host ends when it cannot be opened.
async fn open_core<S: Store + Send + 'static>(
    open: impl FnOnce() -> Result<OpenedHost<S>, Error> + Send + 'static,
    clock: WallClock,
) -> Result<HostTask<S>, HostEnd>
where
    S::Error: Send + Sync + 'static,
{
    // Opening reads the whole file, and may compact it: on a thread for blocking work, so that it holds up no other
    // document (coding standards §14).
    let opened = blocking(open).await;
    let (host, recovered) = match opened {
        Ok(opened) => opened,
        Err(Error::FileChanging) => return Err(HostEnd::FileChanged),
        Err(error) => {
            // Not the error itself, which names the document's file (§6).
            tracing::warn!("a document could not be opened");
            return Err(HostEnd::OpenFailed(error.to_string()));
        }
    };
    let mut task = HostTask::new(host, clock);
    // What recovering made has no window nor connection to go to yet; sent all the same, as any output is.
    task.send(recovered);
    Ok(task)
}

/// Serves `task`'s requests, the windows' first, then the connections' presence, then their other requests (D3162),
/// the times due and the grace before going apart (Taiga #1063),
/// until the program stops, a write to the store fails (D3093) or the document's file is no longer as it was (D3225). Returns the
/// task as it is then. A request for which the whole document is read is served on a thread for blocking work, as opening is: what
/// comes meanwhile waits (D3267).
async fn serve_until_stopped<S: Store + Send + 'static>(
    mut task: HostTask<S>,
    requests: &mut HostRequests,
) -> HostTask<S>
where
    S::Error: Send + Sync + 'static,
{
    // A store that failed while recovering closes the document before anything is served (D3093).
    let mut grace = Grace::default();
    while !task.host.store_failed() && task.file_left.is_none() {
        let deadline = task.host.deadline();
        grace.keep(task.host.waits_to_go_apart());
        let mut asked = None;
        tokio::select! {
            biased;
            // Fails when the program's documents are gone, which stops the document host as well.
            _ = requests.stopping.wait_for(|stopping| *stopping) => break,
            Some(request) = requests.windows.recv() => asked = Some(request),
            Some(request) = requests.presence.recv() => task.serve_presence(request),
            // A frame of steps is taken in one by one, windows served between (D3162).
            () = std::future::ready(()), if task.connections.has_incoming() => task.take_one_step(),
            Some(request) = requests.connections.recv() => task.serve_connection(request),
            () = wake_at(deadline, task.clock) => {
                let output = task.host.tick(task.clock.now());
                task.send(output);
            }
            () = first_replica::WaitingWindows::next_due(task.waiting.as_ref()) => task.refuse_who_waited(),
            () = grace.over() => {
                let output = task.host.grace_over(task.clock.now());
                task.send(output);
            }
        }
        if let Some(request) = asked {
            task = task.served(request).await;
        }
        task.welcome_if_caught_up();
        // Others' turn after each request or step: the windows' and connections' tasks drain their channels, which a
        // burst of steps delivered one after the other would otherwise fill, dropping them as fallen behind (D3081).
        tokio::task::yield_now().await;
    }
    task
}

/// Closes `task`'s core, then its channels, and says how the document host ended.
fn close<S: Store>(task: HostTask<S>, requests: HostRequests) -> HostEnd
where
    S::Error: Send + Sync + 'static,
{
    // Closing ends the live session, which writes: a failure then closes the document as any other (D3093), and what
    // it made goes where all else made here goes.
    let HostTask {
        host,
        windows,
        connections,
        clock,
        file_left,
        ..
    } = task;
    let closed = host.close(clock.now());
    connections.send_last(closed.output.connections);
    // A flush that failed always wins: what the file holds then is not known. A write refused because somebody else
    // changed the file wrote nothing.
    let (end, why) = match (closed.file, file_left) {
        (FileState::Failed, _) => (HostEnd::StoreFailed, WindowGone::Refused),
        (_, Some(why)) => (HostEnd::FileChanged, why),
        (FileState::Changed, None) if closed.store_failed && closed.file_replaced => {
            (HostEnd::FileChanged, WindowGone::FileReplaced)
        }
        // Gone, or only renamed: a look finds out, and the windows ask again until then.
        (FileState::Changed, None) if closed.store_failed => (HostEnd::FileChanged, WindowGone::HostEnded),
        _ if closed.store_failed => (HostEnd::StoreFailed, WindowGone::Refused),
        _ => (HostEnd::Closed, WindowGone::Stopping),
    };
    let_windows_go(windows, why);
    // Closed after the core, so that a connection that sees its channel closed knows the store is closed.
    drop(requests);
    drop(connections);
    end
}

/// Tells each window `why` the document host lets it go as it closes, before its
/// channel of events closes; after a panic, unwinding tells none of them, which they take for a document host that
/// ended (Taiga #1042).
fn let_windows_go(windows: std::collections::BTreeMap<WindowId, WindowChannels>, why: WindowGone) {
    for channels in windows.into_values() {
        channels.let_go(why);
    }
}

/// A running document host: its core, each attached window's channel of events, and the connections' (Taiga #1059).
struct HostTask<S> {
    host: DocumentHost<S>,
    windows: std::collections::BTreeMap<WindowId, WindowChannels>,
    connections: ConnectionChannels,
    /// A first replica's windows that wait for their welcome until a connection has caught up (Taiga #1062); `None`
    /// once they may attach at once, as always for a document that was here.
    waiting: Option<first_replica::WaitingWindows>,
    /// Set once the document's file is no longer the one opened, with what the windows are told: the document host ends.
    file_left: Option<WindowGone>,
    /// The wall clock the core is told the time from.
    clock: WallClock,
}

impl<S: Store> HostTask<S>
where
    S::Error: Send + Sync + 'static,
{
    /// The task of `host`, with no window nor connection attached yet.
    fn new(host: DocumentHost<S>, clock: WallClock) -> Self {
        Self {
            host,
            windows: std::collections::BTreeMap::new(),
            connections: ConnectionChannels::reading(clock),
            waiting: None,
            file_left: None,
            clock,
        }
    }

    /// The task once it served the window's `request`: on a thread for blocking work if the document is read for it.
    async fn served(mut self, request: WindowRequest) -> Self
    where
        S: Send + 'static,
    {
        // A window let go may still have asked: somebody else may be signed in by now, whom it is not to be answered for, nor to
        // act for. Dropping the answer says that it is let go.
        if request
            .window()
            .is_some_and(|window| !self.windows.contains_key(&window))
        {
            return self;
        }
        if !self.reads_the_document_for(&request) {
            self.serve_window(request);
            return self;
        }
        blocking(move || {
            self.serve_window(request);
            self
        })
        .await
    }

    /// Whether serving `request` reads the whole document: signing in to it does while it is locked.
    fn reads_the_document_for(&self, request: &WindowRequest) -> bool {
        match request {
            WindowRequest::Attach { user, .. } => self.host.user().is_none() || self.host.makes_way_for(user),
            _ => false,
        }
    }

    /// Answers with the people records and key slots, once a connection caught up where the document is still coming.
    fn tell_people(&mut self, answer: oneshot::Sender<Result<KeptPeople, Error>>) {
        if let Some(waiting) = &mut self.waiting {
            waiting.wait(answer);
            return;
        }
        let people = self.host.kept_people();
        // Whoever asked stopped waiting: nothing to do.
        let _ = answer.send(people.map_err(|error| Error::Document(Box::new(error))));
    }

    fn serve_window(&mut self, request: WindowRequest) {
        match request {
            WindowRequest::People { answer } => self.tell_people(answer),
            WindowRequest::Attach { user, channels, answer } => self.attach(user, channels, answer),
            WindowRequest::Detach(window) => self.detach(window),
            WindowRequest::ReplaceText {
                window,
                token,
                edit,
                answer,
            } => {
                let (done, output) = self.host.replace_text(window, token, edit, self.clock.now());
                // Events before the answer (D3005): `named` reaches the window before the caret it renames.
                self.send(output);
                // A window that stopped waiting is gone: its detach follows.
                let _ = answer.send(done);
            }
            WindowRequest::Look { window, at } => {
                let output = self.host.look(window, at, self.clock.now());
                self.send(output);
            }
            WindowRequest::ShownTextNow { window, answer } => {
                let (text, output) = self.host.shown_text_now(window, self.clock.now());
                self.send(output);
                // A window detached already is answered nothing: dropping the answer tells it so. One that stopped
                // waiting is gone: its detach follows.
                if let Some(text) = text {
                    let _ = answer.send(text);
                }
            }
            WindowRequest::Page { answer, .. } => {
                // A window that stopped waiting is gone: its detach follows.
                let _ = answer.send(self.host.page());
            }
            WindowRequest::SetPage {
                window,
                token,
                page,
                answer,
            } => self.set_page(window, token, &page, answer),
            WindowRequest::ShownDocument { window, answer } => {
                // As for the text shown.
                if let Some(shown) = self.host.shown_document(window) {
                    let _ = answer.send(shown);
                }
            }
            WindowRequest::TextToExport { window, answer } => {
                // As above.
                if let Some(text) = self.host.text_to_export(window) {
                    let _ = answer.send(text);
                }
            }
            WindowRequest::Branches { answer, .. } => {
                // A window that stopped waiting is gone: its detach follows.
                let _ = answer.send(self.host.branches());
            }
            WindowRequest::ListedPeople { answer, .. } => {
                // A window that stopped waiting is gone: its detach follows.
                let _ = answer.send(self.host.listed_people());
            }
            WindowRequest::MayInvite { invitee, answer, .. } => {
                // As above.
                let _ = answer.send(self.host.may_invite(&invitee));
            }
            WindowRequest::Invite {
                invitee, made, answer, ..
            } => {
                let invited = self.host.invite(&invitee, made, self.clock.now());
                // As above. An invitation whose window is gone stands, and gets a new code.
                let _ = answer.send(invited.map(|output| self.send(output)));
            }
            WindowRequest::CameIn {
                key_slot,
                epoch_keys,
                record,
                answer,
            } => self.came_in(key_slot, epoch_keys, record, answer),
            WindowRequest::HistoryLines { limit, answer, .. } => {
                // A window that stopped waiting is gone: its detach follows.
                let _ = answer.send(self.host.history_lines(limit));
            }
            WindowRequest::VersionVectorNow { answer, .. } => {
                // A window that stopped waiting is gone: its detach follows.
                let _ = answer.send(self.host.version_vector().clone());
            }
            WindowRequest::Select { window, selection } => {
                let output = self.host.select(window, selection, self.clock.now());
                self.send(output);
            }
            WindowRequest::Overview { answer } => {
                let _ = answer.send(self.host.overview());
            }
            WindowRequest::CheckFile { file, answer } => self.check_file(file.as_deref(), answer),
            WindowRequest::LeaveFile { goes_on_with } => {
                self.file_left = Some(if self.host.has_its_file() {
                    // They connect again, to the file the document goes on with.
                    WindowGone::HostEnded
                } else {
                    self.host.why_its_file_left(goes_on_with.as_deref())
                });
            }
            WindowRequest::NoPlaceLeft { answer } => self.no_place_left(answer),
            WindowRequest::DebugFingerprint { answer } => {
                // Dropping the answer says that the document is locked.
                let _ = self
                    .host
                    .main_fingerprint()
                    .is_some_and(|main| answer.send(main).is_ok());
            }
        }
    }

    /// Makes `page` the document's page for the request `token` of `window`: `answer` is told once it is stored.
    fn set_page(
        &mut self,
        window: WindowId,
        token: RequestToken,
        page: &PageSetup,
        answer: oneshot::Sender<Result<(), EditRefusal>>,
    ) {
        let (done, output) = self.host.set_page(window, token, page, self.clock.now());
        // Events before the answer (D3005).
        self.send(output);
        // A window that stopped waiting is gone: its detach follows.
        let _ = answer.send(done);
    }

    /// Somebody came in with a one-time code: `answer` is told once their key slot and the record that says so are stored.
    fn came_in(
        &mut self,
        key_slot: Vec<u8>,
        epoch_keys: Vec<Vec<u8>>,
        record: Vec<u8>,
        answer: oneshot::Sender<Result<(), Error>>,
    ) {
        let output = self.host.take_in_order(key_slot, epoch_keys, record, self.clock.now());
        self.send(output);
        let stored = if self.host.store_failed() {
            Err(Error::StoreFailed)
        } else {
            Ok(())
        };
        // Whoever asked stopped waiting: they come in with their password.
        let _ = answer.send(stored);
    }

    /// Looks whether the document's file is at `file`, as this document host left it (D3225): `answer` is told if so, else the
    /// document host ends.
    fn check_file(&mut self, file: Option<&std::path::Path>, answer: oneshot::Sender<()>) {
        match file {
            // Whoever asked stopped waiting: asked again at the next look.
            Some(path) if self.host.has_its_file_at(path) => {
                let _ = answer.send(());
            }
            Some(path) => self.file_left = Some(self.host.why_its_file_left(Some(path))),
            // Asked before a first replica made its file, or put back since.
            None if self.host.has_its_file() => {}
            None => self.file_left = Some(self.host.why_its_file_left(None)),
        }
    }

    /// No place is left that has the document (D3218): `answer` is told whether that was done.
    fn no_place_left(&mut self, answer: oneshot::Sender<Result<bool, Error>>) {
        let (done, output) = self.host.no_place_left(self.clock.now());
        self.send(output);
        // Not answered when it could not be kept: the document closes. Whoever asked stopped waiting: the program ends.
        if !self.host.store_failed() {
            let _ = answer.send(Ok(done));
        }
    }

    /// Attaches the window of `channels`, whose user `user` is signed in first if nobody is.
    fn attach(&mut self, user: SlotHolder, channels: WindowChannels, answer: oneshot::Sender<Result<Attached, Error>>) {
        let now = self.clock.now();
        if self.host.makes_way_for(&user) {
            let output = self.host.lock(now);
            self.send(output);
            // They ask again, and are told who is signed in.
            let_windows_go(std::mem::take(&mut self.windows), WindowGone::HostEnded);
            if self.host.store_failed() {
                return;
            }
        }
        match self.host.sign_in(user, now) {
            Ok(output) => self.send(output),
            Err(refused) => {
                // A window that stopped waiting is told nothing.
                let _ = answer.send(Err(refused));
                return;
            }
        }
        // A store that failed while recovering closes the document before it is shown (D3093): dropping the answer says so.
        if self.host.store_failed() {
            return;
        }
        let Some((attached, output)) = self.host.attach(now) else {
            return;
        };
        self.windows.insert(attached.window, channels);
        // Events before the answer (D3005).
        self.send(output);
        // A window that stopped waiting has dropped its channel of events: the first event detaches it.
        let _ = answer.send(Ok(attached));
    }

    /// Refuses the windows of a first replica that waited for as long as they may.
    fn refuse_who_waited(&mut self) {
        if let Some(waiting) = &mut self.waiting {
            waiting.refuse_due();
        }
    }

    fn serve_connection(&mut self, request: ConnectionRequest) {
        self.note_caught_up(&request);
        let output = self.connections.serve(&mut self.host, request);
        self.send(output);
    }

    fn serve_presence(&mut self, request: PresenceRequest) {
        let output = self.connections.serve_presence(&mut self.host, request);
        self.send(output);
    }

    fn take_one_step(&mut self) {
        let output = self.connections.take_one_step(&mut self.host);
        self.send(output);
    }

    /// Sends what `output` holds: each connection its events, then each window its events (D3094). A window whose
    /// channel is full has fallen behind, and one whose channel is closed is gone: either is detached (D3081), an
    /// ordinary command of the core, which may end its live session; what those detaches give is sent in turn.
    fn send(&mut self, mut output: HostOutput) {
        loop {
            let rest = self.connections.send(&mut self.host, output);
            let gone = self.deliver(rest.windows);
            if gone.is_empty() {
                return;
            }
            output = HostOutput::default();
            for window in gone {
                let detached = self.detach_window(window, Some(WindowGone::FellBehind));
                output.windows.extend(detached.windows);
                output.connections.extend(detached.connections);
                output.made.extend(detached.made);
            }
        }
    }

    /// Sends each of `events` to its window without waiting, and returns the windows it could not send to.
    fn deliver(&self, events: Vec<(WindowId, WindowEvent)>) -> Vec<WindowId> {
        let mut gone = Vec::new();
        for (window, event) in events {
            let sent = self.windows.get(&window).map(|channels| channels.send(event));
            if let Some(Err(())) = sent {
                gone.push(window);
            }
        }
        gone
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
        self.host.detach(window, self.clock.now())
    }
}

/// How long a device that met another waits, with no connection of the document caught up, before it counts itself
/// apart (the design skeleton's Q1, the owner, 2026-12-18): a blip between two connections does not fork the text.
pub const APART_GRACE: std::time::Duration = std::time::Duration::from_secs(1);

/// The grace before the device counts itself apart, on the monotonic clock: running while the document host waits to
/// go apart, from the moment it began to.
#[derive(Debug, Default)]
struct Grace {
    ends: Option<tokio::time::Instant>,
}

impl Grace {
    /// Starts the grace when the document host `waits` and it is not running; stops it when it no longer waits.
    fn keep(&mut self, waits: bool) {
        if !waits {
            self.ends = None;
        } else if self.ends.is_none() {
            self.ends = Some(tokio::time::Instant::now() + APART_GRACE);
        }
    }

    /// Completes when the grace is over; never while it is not running. Over, it stops.
    async fn over(&mut self) {
        let Some(ends) = self.ends else {
            return std::future::pending().await;
        };
        tokio::time::sleep_until(ends).await;
        self.ends = None;
    }
}

/// Waits until `deadline`, or a second at most, so that a clock set back holds up no session for longer; for ever
/// without one.
async fn wake_at(deadline: Option<HostNow>, clock: WallClock) {
    let Some(deadline) = deadline else {
        return std::future::pending().await;
    };
    let seconds = deadline.wall_seconds.saturating_sub(clock.now().wall_seconds).min(1);
    tokio::time::sleep(std::time::Duration::from_secs(seconds)).await;
}

#[cfg(test)]
mod tests;

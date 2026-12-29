//! A first replica (Taiga #1062, the design skeleton's §2.8, D3190, D3191): the document host of a document this device does not
//! have, until its creating step comes from another device. It has no folder, no store and no replica yet, so that an
//! id that names no document leaves nothing on the disk. It answers the connections as a replica that holds nothing
//! does: an empty have, an empty catch-up, and it keeps what they tell it. The first frame of steps that begins with
//! the document's creating step (D3110) makes the folder and opens the document host, which takes over every
//! connection as it stands. Like every document host, it stays open until the program stops (D3091), the diallers
//! dialling on. A window waits for its welcome until a connection has caught up, up to a time limit, and is otherwise
//! refused as for a document that is not here.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use claudia_core::replication::{Dot, OpeningId, Primitives, Step};
use claudia_core::storage::{KeptPeople, SealedOpening, SealedStep};
use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;

use claudia_core::storage::Store;

use super::{
    AttachedConnections, CatchUpPart, ConnectionEvent, ConnectionKey, ConnectionRequest, HostEnd, HostRequests,
    HostTask, OpenedHost, PRESENCE_REQUESTS, PeerPlace, PeopleBytes, PeopleHave, PresenceOutbox, PresenceRequest,
    Sealing, StepRefusal, WallClock, WindowRequest, close, open_core, serve_until_stopped,
};
use crate::Error;

/// How long a window of a first replica waits for its welcome: until a connection has caught up, or this long, after
/// which it is refused as for a document that is not here (D3190, D3191).
pub const FIRST_REPLICA_WITHIN: Duration = Duration::from_secs(10);

/// The windows that wait for a first replica's welcome, and whether a connection has caught up.
#[derive(Debug)]
pub(super) struct WaitingWindows {
    /// How long each waits.
    within: Duration,
    /// Each window's request, in the order they came, with when it is refused.
    windows: Vec<WaitingWindow>,
    /// Whether the other end of a connection said caught up: from then on, once no frame of steps waits, the windows
    /// are welcomed (D3191).
    caught_up: bool,
}

/// Where the people records and key slots of a document go, for who wants to sign in.
type PeopleAnswer = oneshot::Sender<Result<KeptPeople, Error>>;

/// Somebody who wants to sign in to a first replica: it is known who may once the document came.
#[derive(Debug)]
struct WaitingWindow {
    refused_at: Instant,
    answer: PeopleAnswer,
}

impl WaitingWindows {
    fn new(within: Duration) -> Self {
        Self {
            within,
            windows: Vec::new(),
            caught_up: false,
        }
    }

    /// Keeps that the other end of a connection said caught up.
    pub(super) fn caught_up(&mut self) {
        self.caught_up = true;
    }

    /// Whether the other end of a connection said caught up.
    pub(super) fn has_caught_up(&self) -> bool {
        self.caught_up
    }

    /// Lets a window wait, answered on `answer`.
    pub(super) fn wait(&mut self, answer: PeopleAnswer) {
        self.windows.push(WaitingWindow {
            refused_at: Instant::now() + self.within,
            answer,
        });
    }

    /// Refuses every window whose time is up, as for a document that is not here.
    pub(super) fn refuse_due(&mut self) {
        let now = Instant::now();
        let (due, waiting) = std::mem::take(&mut self.windows)
            .into_iter()
            .partition(|window| window.refused_at <= now);
        self.windows = waiting;
        for window in due {
            refuse(window);
        }
    }

    /// Completes once the first window's time is up; never while none waits.
    pub(super) async fn next_due(this: Option<&Self>) {
        let first = this.and_then(|waiting| waiting.windows.iter().map(|window| window.refused_at).min());
        match first {
            Some(at) => tokio::time::sleep_until(at).await,
            None => std::future::pending().await,
        }
    }

    /// Each window's request, in the order they came, to be served now.
    pub(super) fn into_requests(self) -> impl Iterator<Item = WindowRequest> {
        self.windows
            .into_iter()
            .map(|window| WindowRequest::People { answer: window.answer })
    }
}

/// Refuses `window` as for a document that is not here; one that stopped waiting is gone already.
fn refuse(window: WaitingWindow) {
    let _ = window.answer.send(Err(Error::NoSuchDocument));
}

/// A first frame of steps that begins with the document's creating step.
#[derive(Debug)]
pub(super) struct FirstFrame {
    connection: ConnectionKey,
    steps: Vec<SealedStep>,
    answer: oneshot::Sender<Result<super::Have, StepRefusal>>,
}

/// A first replica's document host before its document came.
#[derive(Debug)]
pub(super) struct Awaiting {
    /// The document: its creating step's dot (D3110).
    document: Dot,
    /// How it is sealed, if it is.
    sealing: Option<Sealing>,
    /// The connections attached, kept as the document host keeps them, which takes them over.
    attached: AttachedConnections,
    /// Each one's channel of events, and its outbox once it subscribed to presence.
    connections: BTreeMap<ConnectionKey, AwaitingConnection>,
    /// The presence and previews that came, in their order, at most [`PRESENCE_REQUESTS`]: handed to the document
    /// host once it opens, as the other end sends its presence before its steps (D3162).
    places: Vec<(ConnectionKey, PeerPlace)>,
    /// The people records and key slots that came, which come before the steps (D3203), at most [`PEOPLE_KEPT`] bytes:
    /// stored before the creating step.
    people: Vec<(ConnectionKey, PeopleBytes)>,
    /// The records of openings that came, at most [`OPENINGS_KEPT`] of each connection: kept before the creating step, which needs its own.
    openings: BTreeMap<OpeningId, (ConnectionKey, SealedOpening)>,
    windows: WaitingWindows,
}

/// The most records of openings a first replica keeps of each connection before its document came: only that of the first step is needed then.
const OPENINGS_KEPT: usize = 1024;

/// The most bytes of people records and key slots a first replica keeps in memory before its document came: 16 MiB, as of
/// steps that wait (D3163).
const PEOPLE_KEPT: usize = 16 * 1024 * 1024;

/// The channels of one connection of a first replica's document host before its document came.
#[derive(Debug)]
struct AwaitingConnection {
    events: mpsc::Sender<ConnectionEvent>,
    /// Where its presence and previews wait to be sent, once it subscribed.
    outbox: Option<Arc<PresenceOutbox>>,
}

/// How waiting for the document ended.
#[derive(Debug)]
enum Waited {
    /// The document came, in this frame of steps.
    Came(Box<Awaiting>, FirstFrame),
    /// The program stops.
    Stopping,
    /// A person put the document's file into the working folder meanwhile (D3225).
    FileCame,
}

/// Runs the document host of a first replica of the document whose creating step is `document` (D3190): until that
/// step comes from another device, it holds nothing and makes nothing on the disk; then it opens its core with
/// `take_in`, which is given the name that step gives the document and makes its file, takes over every connection, and is served as [`super::serve`] serves. Its
/// windows are welcomed once a connection has caught up, each refused as for a document not here after `within`.
pub(crate) async fn serve_first_replica<S: Store + Send + 'static>(
    (document, sealing): (Dot, Option<Sealing>),
    within: Duration,
    take_in: impl FnOnce(&str) -> Result<OpenedHost<S>, Error> + Send + 'static,
    mut requests: HostRequests,
    clock: WallClock,
) -> HostEnd
where
    S::Error: Send + Sync + 'static,
{
    let (awaiting, frame) = match wait_for_the_document((document, sealing), within, &mut requests).await {
        Waited::Came(awaiting, frame) => (awaiting, frame),
        // Nothing was opened: nothing to close. The windows waiting are let go with their answers.
        Waited::Stopping => return HostEnd::Closed,
        // The windows ask again, and are answered from the file.
        Waited::FileCame => return HostEnd::FileChanged,
    };
    let creating = frame.steps.first().and_then(|step| awaiting.read_creating(step));
    let name = creating
        .and_then(super::document_host::name_given_in)
        .unwrap_or_default();
    let mut task = match open_core(move || take_in(&name), clock).await {
        Ok(task) => task,
        Err(end) => return end,
    };
    awaiting.hand_over(&mut task, frame);
    let task = serve_until_stopped(task, &mut requests).await;
    close(task, requests)
}

/// Serves a first replica's document host, waiting for the document whose creating step is `document`, until its
/// first frame of steps comes or the program stops. Its windows wait up to `within` each.
async fn wait_for_the_document(
    (document, sealing): (Dot, Option<Sealing>),
    within: Duration,
    requests: &mut HostRequests,
) -> Waited {
    let mut awaiting = Awaiting {
        document,
        sealing,
        attached: AttachedConnections::default(),
        connections: BTreeMap::new(),
        places: Vec::new(),
        people: Vec::new(),
        openings: BTreeMap::new(),
        windows: WaitingWindows::new(within),
    };
    loop {
        tokio::select! {
            biased;
            // Fails when the program's documents are gone, which stops the document host as well.
            _ = requests.stopping.wait_for(|stopping| *stopping) => return Waited::Stopping,
            Some(request) = requests.windows.recv() => match request {
                WindowRequest::CheckFile { file: Some(_), .. } | WindowRequest::LeaveFile { .. } => {
                    return Waited::FileCame;
                }
                request => awaiting.serve_window(request),
            },
            Some(request) = requests.presence.recv() => awaiting.serve_presence(request),
            Some(request) = requests.connections.recv() => {
                if let Some(frame) = awaiting.serve_connection(request) {
                    return Waited::Came(Box::new(awaiting), frame);
                }
            }
            () = WaitingWindows::next_due(Some(&awaiting.windows)) => awaiting.windows.refuse_due(),
        }
    }
}

impl Awaiting {
    fn serve_window(&mut self, request: WindowRequest) {
        match request {
            WindowRequest::People { answer } => self.windows.wait(answer),
            // It never met another device here.
            WindowRequest::NoPlaceLeft { answer } => {
                let _ = answer.send(Ok(true));
            }
            // Nobody is signed in, no window is attached, and there is no document yet to tell of: dropping the answer says so.
            WindowRequest::Attach { .. }
            | WindowRequest::Detach(_)
            | WindowRequest::ReplaceText { .. }
            | WindowRequest::Look { .. }
            | WindowRequest::ShownTextNow { .. }
            | WindowRequest::VersionVectorNow { .. }
            | WindowRequest::Select { .. }
            | WindowRequest::Branches { .. }
            | WindowRequest::ListedPeople { .. }
            | WindowRequest::MayInvite { .. }
            | WindowRequest::Invite { .. }
            | WindowRequest::CameIn { .. }
            | WindowRequest::HistoryLines { .. }
            | WindowRequest::Overview { .. }
            | WindowRequest::CheckFile { .. }
            | WindowRequest::LeaveFile { .. }
            | WindowRequest::TextToExport { .. }
            | WindowRequest::DebugFingerprint { .. } => {}
        }
    }

    fn serve_presence(&mut self, request: PresenceRequest) {
        match request {
            PresenceRequest::Subscribe { connection, outbox } => {
                // Nothing is known here yet: the outbox is filled once the document host opens.
                if let Some(attached) = self.connections.get_mut(&connection) {
                    attached.outbox = Some(outbox);
                }
            }
            PresenceRequest::Came { connection, place } if self.connections.contains_key(&connection) => {
                if self.places.len() < PRESENCE_REQUESTS {
                    self.places.push((connection, place));
                } else {
                    tracing::debug!("a presence or preview that came before the document was not kept");
                }
            }
            PresenceRequest::Came { .. } => {}
        }
    }

    /// Serves `request`: the first frame of steps that begins with the document's creating step, when it is that.
    fn serve_connection(&mut self, request: ConnectionRequest) -> Option<FirstFrame> {
        match request {
            ConnectionRequest::Receive(_) => {
                tracing::warn!("a step from no connection was passed over: the document has not come yet");
            }
            ConnectionRequest::Attach { to, events, answer } => {
                // Those that ended without their `Closed` reaching here, as when the channel was full.
                let closed: Vec<ConnectionKey> = (self.connections.iter())
                    .filter(|(_, channels)| channels.events.is_closed())
                    .map(|(&key, _)| key)
                    .collect();
                for key in closed {
                    self.detach(key);
                }
                // This end has nothing: its first have is the empty one, as the replica opened empty has.
                let key = self.attached.attach(to, super::Have::default());
                if answer.send((key, super::Have::default())).is_ok() {
                    self.connections
                        .insert(key, AwaitingConnection { events, outbox: None });
                } else {
                    self.detach(key);
                }
            }
            ConnectionRequest::FirstHave { connection, theirs } => {
                self.attached.keep_first_have(connection, theirs);
            }
            ConnectionRequest::CatchUp { connection, answer, .. } => {
                // Nothing here is lacking: the last part, empty, subscribes the connection to every step delivered.
                self.attached.subscribe(connection);
                // A connection that stopped waiting has closed: its `Closed` follows.
                let _ = answer.send(CatchUpPart::LastSteps(Vec::new()));
            }
            ConnectionRequest::Steps {
                connection,
                steps,
                answer,
            } if self.connections.contains_key(&connection) => return self.first_frame(connection, steps, answer),
            // Lock entries need their steps, which have not come: none is taken in, which the empty have says, so the
            // other end offers them again once the document came (D3162). A connection that stopped waiting has
            // closed: its `Closed` follows.
            ConnectionRequest::Locks { answer, .. } => {
                let _ = answer.send(Ok(super::Have::default()));
            }
            // It sends no step, before which a record would go.
            ConnectionRequest::OpeningRecords { answer, .. } => {
                let _ = answer.send(Vec::new());
            }
            ConnectionRequest::Openings { connection, records } => {
                if let Some(connection) = connection {
                    self.openings_came(connection, records);
                }
            }
            // Nothing is here yet. A connection that stopped waiting has closed: its `Closed` follows.
            ConnectionRequest::PeopleHere { answer } => {
                let _ = answer.send(PeopleHave::default());
            }
            ConnectionRequest::LackingPeople { connection, answer, .. } => {
                self.attached.subscribe_to_people(connection);
                let _ = answer.send(Vec::new());
            }
            ConnectionRequest::People {
                connection,
                people,
                answer,
            } => {
                let _ = answer.send(self.people_came(connection, people));
            }
            // Nothing here: no lock entry and no acknowledgement to catch up. A connection that stopped waiting has
            // closed: its `Closed` follows.
            ConnectionRequest::LockCatchUp { answer, .. } => {
                let _ = answer.send((Vec::new(), Vec::new()));
            }
            // From a connection that closed already, its answer dropped; or an acknowledgement, about steps this
            // device does not have yet, which the other end makes again as it takes more in.
            ConnectionRequest::Steps { .. } | ConnectionRequest::Acknowledgement { .. } => {}
            ConnectionRequest::CaughtUpReceived(connection) => {
                if self.attached.has(connection) {
                    self.attached.caught_up_received(connection);
                    self.windows.caught_up();
                }
            }
            ConnectionRequest::Closed(connection) => self.detach(connection),
        }
        None
    }

    /// Keeps `people` that came on `connection` until the document came; those from no connection attached are passed
    /// over. Refused when more came than is kept.
    fn people_came(&mut self, connection: Option<ConnectionKey>, people: PeopleBytes) -> Result<(), StepRefusal> {
        let Some(connection) = connection.filter(|connection| self.connections.contains_key(connection)) else {
            return Ok(());
        };
        people.check_limits()?;
        let kept: usize = self.people.iter().map(|(_, people)| people.size()).sum();
        if kept + people.size() > PEOPLE_KEPT {
            tracing::warn!("more people records and key slots came before a document than are kept");
            return Err(StepRefusal::Limit);
        }
        self.people.push((connection, people));
        Ok(())
    }

    /// Keeps the records of openings that came on `connection` until the document came: those its opening signed, each once, and only so many of
    /// each connection, but always that of the opening which made the document. Others come again as devices are asked anew.
    fn openings_came(&mut self, connection: ConnectionKey, records: Vec<SealedOpening>) {
        let Some(checks) = self.sealing.as_ref().map(Sealing::checks) else {
            return;
        };
        if !self.connections.contains_key(&connection) {
            return;
        }
        let mut brought = self.openings.values().filter(|(from, _)| *from == connection).count();
        for record in records {
            let has_room = brought < OPENINGS_KEPT || record.id == self.document.opening;
            if has_room && !self.openings.contains_key(&record.id) && checks.opening(&record).is_some() {
                brought += 1;
                self.openings.insert(record.id, (connection, record));
            }
        }
    }

    /// Forgets `connection`, and the presence, previews, people records and key slots it brought.
    fn detach(&mut self, connection: ConnectionKey) {
        self.attached.detach(connection);
        self.connections.remove(&connection);
        self.places.retain(|(from, _)| *from != connection);
        self.people.retain(|(from, _)| *from != connection);
        self.openings.retain(|_, (from, _)| *from != connection);
    }

    /// `steps` from `connection` as the first frame, when they begin with the document's creating step; refused as
    /// malformed otherwise, as the document this device dialled for begins with it (D3110, D3162), which closes the
    /// connection. A frame of no steps is answered with the empty have.
    fn first_frame(
        &self,
        connection: ConnectionKey,
        steps: Vec<SealedStep>,
        answer: oneshot::Sender<Result<super::Have, StepRefusal>>,
    ) -> Option<FirstFrame> {
        let Some(first) = steps.first() else {
            // A connection that stopped waiting has closed: its `Closed` follows.
            let _ = answer.send(Ok(super::Have::default()));
            return None;
        };
        if self.read_creating(first).is_some() {
            return Some(FirstFrame {
                connection,
                steps,
                answer,
            });
        }
        // Untrusted input (coding standards §6): said without the step.
        tracing::warn!("another device sent a first replica something other than its creating step first");
        // A connection that stopped waiting has closed: its `Closed` follows.
        let _ = answer.send(Err(StepRefusal::Malformed));
        None
    }

    /// `step` read, if it is the document's creating step.
    fn read_creating(&self, step: &SealedStep) -> Option<Step<Primitives>> {
        let Some(sealing) = &self.sealing else {
            let read = step.unseal().ok().filter(Step::is_creating);
            return read.filter(|step| step.id == self.document);
        };
        let (_, record) = self.openings.get(&self.document.opening)?;
        sealing.read_creating(step, record)
    }

    /// Hands every connection, what came before the document, and the waiting windows to `task`, whose document host
    /// has just opened the document's folder, its replica empty; then the first frame, to be taken in step by step.
    fn hand_over<S: Store>(self, task: &mut HostTask<S>, frame: FirstFrame)
    where
        S::Error: Send + Sync + 'static,
    {
        // Under the keys they had, and keys go on after every one given before, also to connections closed since,
        // whose `Closed` may still come (D3191).
        let caught_up = task.host.take_over_connections(self.attached);
        let mut outboxes = Vec::new();
        for (key, channels) in self.connections {
            task.connections.adopt(key, channels.events);
            outboxes.extend(channels.outbox.map(|outbox| (key, outbox)));
        }
        // Before any step, as they came (D3203).
        for (connection, people) in self.people {
            // Whoever sent them was answered as they came.
            let (answer, _) = oneshot::channel();
            task.serve_connection(ConnectionRequest::People {
                connection: Some(connection),
                people,
                answer,
            });
        }
        for (connection, record) in self.openings.into_values() {
            let records = vec![record];
            let connection = Some(connection);
            task.serve_connection(ConnectionRequest::Openings { connection, records });
        }
        // A caught up that came before the document is told now, as if it came at the hand-over: this device
        // acknowledges, is connected, and counts the document met (Taiga #1063).
        for connection in caught_up {
            task.serve_connection(ConnectionRequest::CaughtUpReceived(connection));
        }
        for (connection, outbox) in outboxes {
            task.serve_presence(PresenceRequest::Subscribe { connection, outbox });
        }
        for (connection, place) in self.places {
            task.serve_presence(PresenceRequest::Came { connection, place });
        }
        task.waiting = Some(self.windows);
        task.serve_connection(ConnectionRequest::Steps {
            connection: frame.connection,
            steps: frame.steps,
            answer: frame.answer,
        });
    }
}

impl<S: Store> HostTask<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Welcomes a first replica's waiting windows once a connection has caught up and no frame of steps waits to be
    /// taken in (Taiga #1062); from then on, windows attach at once.
    pub(super) fn welcome_if_caught_up(&mut self) {
        let caught_up = self.waiting.as_ref().is_some_and(WaitingWindows::has_caught_up);
        if !caught_up || self.connections.has_incoming() {
            return;
        }
        if let Some(waiting) = self.waiting.take() {
            for request in waiting.into_requests() {
                self.serve_window(request);
            }
        }
    }

    /// Keeps, for a first replica's waiting windows, that `request` says a connection caught up.
    pub(super) fn note_caught_up(&mut self, request: &ConnectionRequest) {
        if let (ConnectionRequest::CaughtUpReceived(_), Some(waiting)) = (request, &mut self.waiting) {
            waiting.caught_up();
        }
    }
}

#[cfg(test)]
mod tests;

//! The document host of a first replica, driven over its channels as `documents` and the connections drive it.

use claudia_core::replication::{AllowAll, AuthorId, Key, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica};
use claudia_core::storage::{MemoryStore, SealedStep};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use super::*;
use crate::host::{
    CONNECTION_REQUESTS, DocumentHost, HostEnd, HostNow, HostOutput, WindowRequest, serve_first_replica,
    window_channels,
};
use crate::program::{DocumentFolder, Settings};

/// A creating step another device made, of the first paragraph break.
fn creating_step() -> SealedStep {
    let first_break = Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("text"),
        after: None,
        text: PARAGRAPH_BREAK.to_string(),
    }]);
    let mut replica = Replica::new(OpeningId::from_random(5));
    SealedStep::seal(replica.create(AuthorId(5), 0, first_break, &AllowAll).unwrap())
}

/// A first replica's document host of the document `creating` creates, running, and the ends of its channels.
struct Running {
    windows: mpsc::UnboundedSender<WindowRequest>,
    connections: mpsc::Sender<ConnectionRequest>,
    presence: mpsc::Sender<PresenceRequest>,
    stopping: watch::Sender<bool>,
    task: JoinHandle<HostEnd>,
    folder: std::path::PathBuf,
}

/// Opens the document in `folder` on a store in memory, as `documents` does once the creating step came.
fn open_in(folder: std::path::PathBuf) -> impl FnOnce() -> Result<(DocumentHost<MemoryStore>, HostOutput), Error> {
    move || {
        let now = HostNow { wall_seconds: 0 };
        DocumentHost::open(DocumentFolder::open(&folder)?, &Settings::default(), now, |_| {
            Ok(MemoryStore::default())
        })
    }
}

impl Running {
    fn start(test: &str, creating: &SealedStep, within: Duration) -> Self {
        let folder = std::env::temp_dir()
            .join("claudia-server-unit")
            .join(format!("{}-first-replica-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        Self::start_opening(creating, within, folder.clone(), open_in(folder))
    }

    fn start_opening(
        creating: &SealedStep,
        within: Duration,
        folder: std::path::PathBuf,
        open: impl FnOnce() -> Result<(DocumentHost<MemoryStore>, HostOutput), Error> + Send + 'static,
    ) -> Self {
        let (windows, windows_requests) = mpsc::unbounded_channel();
        let (connections, connections_requests) = mpsc::channel(CONNECTION_REQUESTS);
        let (presence, presence_requests) = mpsc::channel(PRESENCE_REQUESTS);
        let (stopping, stopped) = watch::channel(false);
        let requests = HostRequests {
            windows: windows_requests,
            connections: connections_requests,
            presence: presence_requests,
            stopping: stopped,
        };
        let task = tokio::spawn(serve_first_replica(creating.id, within, open, requests));
        Self {
            windows,
            connections,
            presence,
            stopping,
            task,
            folder,
        }
    }

    /// Attaches a connection: its key and the have it was answered with, and its channel of events.
    async fn attach(&self) -> (ConnectionKey, super::super::Have, mpsc::Receiver<ConnectionEvent>) {
        let (events, received) = mpsc::channel(8);
        let (answer, answered) = oneshot::channel();
        self.connections
            .send(ConnectionRequest::Attach { events, answer })
            .await
            .unwrap();
        let (key, have) = answered.await.unwrap();
        (key, have, received)
    }

    /// Sends `steps` from `connection`: the answer, `None` when it was dropped.
    async fn steps(
        &self,
        connection: ConnectionKey,
        steps: Vec<SealedStep>,
    ) -> Option<Result<super::super::Have, StepRefusal>> {
        let (answer, answered) = oneshot::channel();
        let request = ConnectionRequest::Steps {
            connection,
            steps,
            answer,
        };
        self.connections.send(request).await.unwrap();
        answered.await.ok()
    }

    /// A window's attach, sent: its answer, once it comes.
    fn window(&self) -> oneshot::Receiver<Result<Attached, Error>> {
        let (channels, _ends) = window_channels();
        let (answer, answered) = oneshot::channel();
        self.windows.send(WindowRequest::Attach { channels, answer }).unwrap();
        answered
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Taiga #1062, D3191: before the document comes, the document host answers as a replica that holds nothing, makes
/// nothing on the disk, and keeps how each connection stands; the creating step makes the document, every connection is
/// taken over under its key, and the window that waited is welcomed once a connection caught up.
#[tokio::test]
async fn a_first_replica_holds_nothing_until_its_creating_step_comes_and_then_takes_its_connections_over() {
    let creating = creating_step();
    let mut host = Running::start("comes", &creating, Duration::from_secs(60));
    let (fingerprint, no_fingerprint) = oneshot::channel();
    host.windows
        .send(WindowRequest::DebugFingerprint { answer: fingerprint })
        .unwrap();
    assert!(no_fingerprint.await.is_err(), "no fingerprint before the document");
    host.connections
        .send(ConnectionRequest::Receive(creating.clone()))
        .await
        .unwrap();
    let (first, have, mut events) = host.attach().await;
    assert_eq!(have, super::super::Have::default());
    let (gone, _, dropped) = host.attach().await;
    drop(dropped);
    // The one whose channel closed is forgotten as the next attaches; its key is never given again.
    let (third, _, _third_events) = host.attach().await;
    assert_eq!((first.0, gone.0, third.0), (0, 1, 2));
    let outbox = Arc::new(PresenceOutbox::default());
    let subscribe = PresenceRequest::Subscribe {
        connection: first,
        outbox: Arc::clone(&outbox),
    };
    host.presence.send(subscribe).await.unwrap();
    let place = PeerPlace::Presence {
        opening: OpeningId::from_random(9),
        number: 1,
        body: vec![0],
    };
    let unknown = PresenceRequest::Came {
        connection: ConnectionKey(9),
        place: place.clone(),
    };
    host.presence.send(unknown).await.unwrap();
    host.presence
        .send(PresenceRequest::Came {
            connection: first,
            place,
        })
        .await
        .unwrap();
    let (answer, part) = oneshot::channel();
    let catch_up = ConnectionRequest::CatchUp {
        connection: first,
        theirs: super::super::Have::default(),
        sent: 0,
        answer,
    };
    host.connections.send(catch_up).await.unwrap();
    assert_eq!(part.await.unwrap(), CatchUpPart::LastSteps(Vec::new()));
    assert_eq!(
        host.steps(first, Vec::new()).await,
        Some(Ok(super::super::Have::default()))
    );
    assert_eq!(host.steps(ConnectionKey(7), vec![creating.clone()]).await, None);
    host.connections.send(ConnectionRequest::Closed(third)).await.unwrap();
    let waiting = host.window();
    host.connections
        .send(ConnectionRequest::CaughtUpReceived(first))
        .await
        .unwrap();
    assert!(!host.folder.exists(), "nothing on the disk before the document");
    let taken = host.steps(first, vec![creating.clone()]).await.unwrap().unwrap();
    assert!(taken.steps.contains(creating.id));
    assert!(host.folder.exists());
    let welcome = waiting.await.unwrap().unwrap();
    assert!(welcome.version_vector.contains(creating.id));
    let (next, have, _next_events) = host.attach().await;
    assert_eq!(next.0, 3, "no key given before the document is given again");
    assert!(have.steps.contains(creating.id));
    // The connection taken over is subscribed: a step from no connection goes to it.
    let mut author = Replica::new(OpeningId::from_random(8));
    author.receive(creating.unseal().unwrap(), &AllowAll).unwrap();
    let typed = SealedStep::seal(author.make(AuthorId(8), 0, Primitives(Vec::new()), &AllowAll).unwrap());
    host.connections
        .send(ConnectionRequest::Receive(typed.clone()))
        .await
        .unwrap();
    assert_eq!(events.recv().await, Some(ConnectionEvent::Steps(vec![typed])));
    host.stopping.send_replace(true);
    assert_eq!((&mut host.task).await.unwrap(), HostEnd::Closed);
}

/// D3191: a window waits up to its time, and is then refused as for a document not here; the program's stop ends a
/// first replica that holds nothing, with nothing to close.
#[tokio::test(start_paused = true)]
async fn a_window_of_a_first_replica_is_refused_after_its_time_and_the_stop_ends_it() {
    let creating = creating_step();
    let mut host = Running::start("refused", &creating, Duration::from_secs(10));
    let refused = host.window().await.unwrap();
    assert!(matches!(refused, Err(Error::NoSuchDocument)), "{refused:?}");
    host.stopping.send_replace(true);
    assert_eq!((&mut host.task).await.unwrap(), HostEnd::Closed);
}

/// D3110: another document's creating step first is refused as malformed; the first replica waits on.
#[tokio::test]
async fn a_first_replica_refuses_another_documents_creating_step() {
    let creating = creating_step();
    let host = Running::start("other", &creating, Duration::from_secs(60));
    let (connection, _, _events) = host.attach().await;
    let mut other = Replica::new(OpeningId::from_random(6));
    let elsewhere = SealedStep::seal(other.create(AuthorId(6), 0, Primitives(Vec::new()), &AllowAll).unwrap());
    assert_eq!(
        host.steps(connection, vec![elsewhere]).await,
        Some(Err(StepRefusal::Malformed))
    );
    assert!(!host.folder.exists());
    assert!(host.steps(connection, vec![creating.clone()]).await.unwrap().is_ok());
}

/// D3093: a document that cannot be opened once its creating step came ends the document host with the reason.
#[tokio::test]
async fn a_first_replica_whose_document_cannot_be_opened_ends_with_the_reason() {
    let creating = creating_step();
    let folder = std::env::temp_dir().join("claudia-server-unit-never");
    let mut host = Running::start_opening(&creating, Duration::from_secs(60), folder, || {
        Err(Error::Document("cannot".into()))
    });
    let (connection, _, _events) = host.attach().await;
    assert_eq!(host.steps(connection, vec![creating]).await, None);
    assert!(matches!((&mut host.task).await.unwrap(), HostEnd::OpenFailed(_)));
}

//! The document host of a first replica, driven over its channels as `documents` and the connections drive it.

use claudia_core::replication::{
    AllowAll, AuthorId, Key, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica, VersionVector,
};
use claudia_core::storage::{MemoryStore, SealedStep};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use super::*;
use crate::host::{
    CONNECTION_REQUESTS, DocumentHost, HostEnd, HostNow, HostOutput, WallClock, WindowRequest, serve_first_replica,
};
use crate::program::{DocumentFolder, Settings};

/// A creating step another device made, of the first paragraph break.
fn creating_step() -> SealedStep {
    let first_break = Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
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
fn open_in(folder: std::path::PathBuf) -> impl FnOnce(&str) -> Result<(DocumentHost<MemoryStore>, HostOutput), Error> {
    move |_| {
        let now = HostNow { wall_seconds: 0 };
        crate::signed_in::open_host(
            "Ana",
            DocumentFolder::open(&folder, folder.join("Letter.claudia"))?,
            &Settings::default(),
            now,
            |_| Ok(MemoryStore::default()),
        )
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
        open: impl FnOnce(&str) -> Result<(DocumentHost<MemoryStore>, HostOutput), Error> + Send + 'static,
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
        let task = tokio::spawn(serve_first_replica(
            (creating.id, None),
            within,
            open,
            requests,
            WallClock::SYSTEM,
        ));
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
            .send(ConnectionRequest::Attach {
                to: crate::host::ToPeer::SOME,
                events,
                answer,
            })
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

    /// What a window asks first, to sign in: its answer, once it comes.
    fn window(&self) -> oneshot::Receiver<Result<KeptPeople, Error>> {
        let (answer, answered) = oneshot::channel();
        self.windows.send(WindowRequest::People { answer }).unwrap();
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
    assert!(waiting.await.unwrap().is_ok());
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
    // Its caught up, which came before the document, was told at the hand-over: this device acknowledged.
    let Some(ConnectionEvent::Acknowledgement(acknowledgement)) = events.recv().await else {
        panic!("the caught up before the document is acknowledged at the hand-over");
    };
    assert_eq!(acknowledgement.steps, VersionVector::default());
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
    let mut host = Running::start_opening(&creating, Duration::from_secs(60), folder, |_| {
        Err(Error::Document("cannot".into()))
    });
    let (connection, _, _events) = host.attach().await;
    assert_eq!(host.steps(connection, vec![creating]).await, None);
    assert!(matches!((&mut host.task).await.unwrap(), HostEnd::OpenFailed(_)));
}

/// A presence of the opening `opening`, on main, with one window.
fn presence_of(opening: u64) -> PeerPlace {
    let body = crate::host::PresenceBody {
        author: AuthorId(opening),
        name: String::new(),
        colour: crate::host::author_colour(AuthorId(opening)).to_owned(),
        branch: crate::host::PresenceBranch::Main,
        windows: vec![crate::host::PeerWindowPlace {
            window: 0,
            caret: None,
            selection: None,
        }],
    };
    PeerPlace::Presence {
        opening: OpeningId::from_random(opening.into()),
        number: 1,
        body: body.encode(),
    }
}

/// D3162, D3191: the presence another device sends before its steps is kept, up to 64, and handed to the document
/// host once the document came, which passes it on; that of a connection closed meanwhile, or not attached, is not.
#[tokio::test]
async fn presences_that_came_before_the_document_are_kept_up_to_64_and_passed_on_once_it_came() {
    let creating = creating_step();
    let host = Running::start("presences", &creating, Duration::from_secs(60));
    let (from, _, _from_events) = host.attach().await;
    let (other, _, _other_events) = host.attach().await;
    let (closing, _, _closing_events) = host.attach().await;
    let outbox = Arc::new(PresenceOutbox::default());
    let subscribe = PresenceRequest::Subscribe {
        connection: other,
        outbox: Arc::clone(&outbox),
    };
    host.presence.send(subscribe).await.unwrap();
    let came = |connection, opening| PresenceRequest::Came {
        connection,
        place: presence_of(opening),
    };
    host.presence.send(came(closing, 1000)).await.unwrap();
    // From no connection attached here: not kept, and so it takes no place of the 64.
    host.presence.send(came(ConnectionKey(9), 999)).await.unwrap();
    host.connections.send(ConnectionRequest::Closed(closing)).await.unwrap();
    for opening in 1..=65 {
        host.presence.send(came(from, opening)).await.unwrap();
    }
    host.steps(from, vec![creating]).await.unwrap().unwrap();
    let passed_on: Vec<OpeningId> = outbox
        .take()
        .into_iter()
        .filter_map(|place| match place {
            PeerPlace::Presence { opening, .. } => Some(opening),
            PeerPlace::Preview { .. } => None,
        })
        .collect();
    // This device's own presence goes with them, under an opening drawn as the document opened.
    let others: Vec<OpeningId> = (1..=1000).map(OpeningId::from_random).collect();
    let kept: Vec<OpeningId> = (1..=64).map(OpeningId::from_random).collect();
    let passed_on: Vec<OpeningId> = passed_on
        .into_iter()
        .filter(|opening| others.contains(opening))
        .collect();
    assert_eq!(passed_on, kept);
}

/// D3191: a window is welcomed only once a connection attached here said caught up, never for one that is not.
#[tokio::test]
async fn a_window_waits_for_a_caught_up_from_a_connection_attached_here() {
    let creating = creating_step();
    let host = Running::start("caught-up", &creating, Duration::from_secs(60));
    let (connection, _, _events) = host.attach().await;
    let mut waiting = host.window();
    host.connections
        .send(ConnectionRequest::CaughtUpReceived(ConnectionKey(9)))
        .await
        .unwrap();
    host.steps(connection, vec![creating.clone()]).await.unwrap().unwrap();
    // Once this is answered, every request before it has been served.
    let (fingerprint, fingerprinted) = oneshot::channel();
    host.windows
        .send(WindowRequest::DebugFingerprint { answer: fingerprint })
        .unwrap();
    fingerprinted.await.unwrap();
    assert!(
        waiting.try_recv().is_err(),
        "not welcomed before a connection caught up"
    );
    host.connections
        .send(ConnectionRequest::CaughtUpReceived(connection))
        .await
        .unwrap();
    assert!(waiting.await.unwrap().is_ok());
}

/// D3191: lock entries and a lock catch-up before the document are answered as by a replica that holds nothing; a
/// window that attaches once the document came, with no connection caught up yet, waits too, and is refused after its
/// time, the document host going on.
#[tokio::test(start_paused = true)]
async fn a_window_after_the_document_came_waits_for_a_caught_up_and_is_refused_after_its_time() {
    let creating = creating_step();
    let host = Running::start("after", &creating, Duration::from_secs(10));
    // A connection that stopped waiting for its attach is forgotten; an outbox of no connection is passed over.
    let (events, _) = mpsc::channel(8);
    let (answer, _) = oneshot::channel();
    host.connections
        .send(ConnectionRequest::Attach {
            to: crate::host::ToPeer::SOME,
            events,
            answer,
        })
        .await
        .unwrap();
    let outbox = Arc::new(PresenceOutbox::default());
    host.presence
        .send(PresenceRequest::Subscribe {
            connection: ConnectionKey(9),
            outbox,
        })
        .await
        .unwrap();
    let (connection, _, _events) = host.attach().await;
    assert_eq!(
        connection,
        ConnectionKey(1),
        "the key of the one forgotten is not given again"
    );
    let (answer, entries) = oneshot::channel();
    host.connections
        .send(ConnectionRequest::Locks {
            connection,
            locks: super::super::LockEntries::default(),
            answer,
        })
        .await
        .unwrap();
    assert_eq!(entries.await.unwrap(), Ok(super::super::Have::default()));
    host.steps(connection, vec![creating.clone()]).await.unwrap().unwrap();
    let refused = host.window().await.unwrap();
    assert!(matches!(refused, Err(Error::NoSuchDocument)), "{refused:?}");
    host.connections
        .send(ConnectionRequest::CaughtUpReceived(connection))
        .await
        .unwrap();
    assert!(host.window().await.unwrap().is_ok());
}

/// D3203: what a connection brought goes with it, as it sends it again on the next one; what the others brought is stored
/// with the document, and what is asked for in between is answered with nothing.
#[tokio::test]
async fn a_first_replica_keeps_the_people_only_of_connections_that_stand() {
    let creating = creating_step();
    let host = Running::start("people", &creating, Duration::from_secs(60));
    let (gone, _, _gone_events) = host.attach().await;
    let (standing, _, _events) = host.attach().await;
    let record = |bytes: &[u8]| PeopleBytes {
        records: vec![bytes.to_vec()],
        ..PeopleBytes::default()
    };
    for (connection, people) in [(gone, record(b"junk")), (standing, record(b"Ana"))] {
        let (answer, answered) = oneshot::channel();
        let request = ConnectionRequest::People {
            connection: Some(connection),
            people,
            answer,
        };
        host.connections.send(request).await.unwrap();
        assert_eq!(answered.await.unwrap(), Ok(()));
    }
    let lacking = || async {
        let (answer, answered) = oneshot::channel();
        let request = ConnectionRequest::LackingPeople {
            connection: standing,
            theirs: PeopleHave::default(),
            answer,
        };
        host.connections.send(request).await.unwrap();
        answered.await.unwrap()
    };
    assert_eq!(lacking().await, []);
    host.connections.send(ConnectionRequest::Closed(gone)).await.unwrap();
    host.steps(standing, vec![creating.clone()]).await.unwrap().unwrap();
    assert_eq!(lacking().await, [record(b"Ana")]);
}

/// Must not break: E18.9. The key risk of a first copy: somebody sends records of openings that crowd out the one it needs, or a false one
/// under its id, and the document never comes.
#[test]
fn must_not_break_no_other_record_keeps_out_that_of_the_opening_that_made_the_document() {
    use claudia_encrypt::OpeningKey;

    let new = crate::sealed_document::NewDocument::draw();
    let start = crate::sealed_document::nothing_but_a_paragraph();
    let made = new.make_in(MemoryStore::default(), start);
    let creating = made.store().step(new.id.creating_step()).unwrap().unwrap();
    let real = made.store().openings().unwrap().remove(0);
    let ana = crate::signed_in::founder(new.id).holder();
    let people = crate::signed_in::founders_people(new.id).unwrap();
    let another = || {
        let key = Arc::new(OpeningKey::draw().unwrap());
        let who = (ana.user, Arc::clone(&ana.signing));
        let seals = crate::sealed_document::seals(new.id.creating_step(), &key, who, &people, &[]);
        seals.opening_record().unwrap()
    };
    let others: Vec<SealedOpening> = (0..OPENINGS_KEPT + 5).map(|_| another()).collect();
    let forged = SealedOpening {
        id: real.id,
        bytes: others[0].bytes.clone(),
    };
    let mut awaiting = Awaiting {
        document: new.id.creating_step(),
        sealing: Some(Sealing::new(new.id.creating_step(), crate::sealed_document::DEVICE)),
        attached: AttachedConnections::default(),
        connections: BTreeMap::new(),
        places: Vec::new(),
        people: Vec::new(),
        openings: BTreeMap::new(),
        windows: WaitingWindows::new(Duration::ZERO),
    };
    let [stranger, anas, gone] = [1, 2, 3].map(ConnectionKey);
    for connection in [stranger, anas] {
        let (events, _) = mpsc::channel(1);
        awaiting
            .connections
            .insert(connection, AwaitingConnection { events, outbox: None });
    }
    awaiting.openings_came(stranger, [vec![forged], others[1..].to_vec()].concat());
    assert_eq!(awaiting.openings.len(), OPENINGS_KEPT);
    assert!(
        awaiting.read_creating(&creating).is_none(),
        "its record is not here yet"
    );
    awaiting.openings_came(gone, vec![others[0].clone()]);
    assert_eq!(awaiting.openings.len(), OPENINGS_KEPT);
    awaiting.openings_came(anas, vec![others[0].clone()]);
    assert_eq!(
        awaiting.openings.len(),
        OPENINGS_KEPT + 1,
        "another has room of its own"
    );
    awaiting.openings_came(stranger, vec![real]);
    assert!(awaiting.read_creating(&creating).is_some());
    let changed = SealedStep {
        bytes: [&creating.bytes[..], &[0]].concat(),
        ..creating
    };
    assert!(awaiting.read_creating(&changed).is_none());
    // Only its signature: what is in it could still be read.
    let mut unsigned = SealedStep {
        bytes: changed.bytes[..changed.bytes.len() - 1].to_vec(),
        ..changed
    };
    *unsigned.bytes.last_mut().unwrap() ^= 1;
    assert!(awaiting.read_creating(&unsigned).is_none());
    awaiting.detach(anas);
    assert_eq!(
        awaiting.openings.len(),
        OPENINGS_KEPT + 1,
        "the stranger's and the real one"
    );
    awaiting.detach(stranger);
    assert!(awaiting.openings.is_empty());
}

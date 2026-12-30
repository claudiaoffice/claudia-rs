use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, Key, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica,
};

use claudia_core::replication::Step;
use claudia_core::storage::{
    BlobAddress, CoverLine, DroppedForGood, DroppedKeySlot, EpochKeysHash, KeptPeople, MemoryStore, SealedEpochKeys,
    SealedKeySlot, SealedLock, SealedOpening, SealedPeopleRecord, SealedStep, TakeBack,
};
use tokio::sync::mpsc::error::TryRecvError;

use super::*;
use crate::program::{DocumentFolder, Settings};

fn insert(after: Option<Dot>, text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after,
        text: text.to_owned(),
    }])
}

/// A document host's task on a document that reads "Hi", in a folder of its own for `test`, and the step that typed
/// it.
fn on_hi(test: &str) -> (std::path::PathBuf, HostTask<MemoryStore>, Dot) {
    let path = std::env::temp_dir()
        .join("claudia-server-unit")
        .join(format!("{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let mut replica = Replica::new(OpeningId::from_random(3));
    let created = replica
        .create(AuthorId(3), 0, insert(None, &PARAGRAPH_BREAK.to_string()), &AllowAll)
        .expect("an empty replica creates")
        .id;
    let hi = replica
        .make(AuthorId(3), 0, insert(Some(created), "Hi"), &AllowAll)
        .expect("nothing holds it")
        .id;
    let store = replica.store().clone();
    let (host, _) = crate::signed_in::open_host(
        "Ana",
        DocumentFolder::open(&path, path.join("Letter.claudia")).expect("the folder opens"),
        &Settings::default(),
        HostNow { wall_seconds: 0 },
        |_| Ok(store),
    )
    .expect("the document opens");
    let task = HostTask::new(host, WallClock::SYSTEM);
    (path, task, hi)
}

/// `window` types "!" after `hi` at the time `seconds`, which begins its live session.
fn type_after<S: Store>(host: &mut DocumentHost<S>, window: WindowId, hi: Dot, seconds: u64) -> HostOutput
where
    S::Error: Send + Sync + 'static,
{
    let edit = TextEdit {
        after: Some(WindowCharId::Real(hi)),
        remove: None,
        text: "!".to_owned(),
    };
    let (done, output) = host.replace_text(
        window,
        RequestToken("1".to_owned()),
        edit,
        HostNow { wall_seconds: seconds },
    );
    assert!(done.is_ok(), "{done:?}");
    output
}

/// A connection attached through `task`'s channels and subscribed to live steps, as after its catch-up.
fn subscribed<S: Store>(task: &mut HostTask<S>) -> mpsc::Receiver<ConnectionEvent>
where
    S::Error: Send + Sync + 'static,
{
    let (events, receiver) = mpsc::channel(4);
    let (answer, mut answered) = oneshot::channel();
    task.serve_connection(ConnectionRequest::Attach {
        to: crate::host::ToPeer::SOME,
        events,
        answer,
    });
    let (connection, theirs) = answered.try_recv().expect("attached at once");
    let (answer, mut part) = oneshot::channel();
    task.serve_connection(ConnectionRequest::CatchUp {
        connection,
        theirs,
        sent: 0,
        answer,
    });
    assert!(
        matches!(part.try_recv(), Ok(CatchUpPart::LastSteps(_))),
        "it lacks nothing"
    );
    receiver
}

/// The one step `event` carries, unsealed.
fn the_step_of(event: ConnectionEvent) -> Step<Primitives> {
    let ConnectionEvent::Steps(steps) = event else {
        panic!("steps, not {event:?}");
    };
    let [sealed] = steps.as_slice() else {
        panic!("one step, not {steps:?}");
    };
    sealed.unseal().expect("sealed as stored")
}

/// A window falls behind while its session is live: it is detached, an ordinary command of the core, its session
/// ends, and the result that made goes out to the connections, not only what goes to the windows.
#[test]
fn a_window_that_fell_behind_is_detached_and_what_ending_its_session_made_is_sent() {
    let (path, mut task, hi) = on_hi("fell-behind");
    let mut connection = subscribed(&mut task);
    let (channels, (kept_open, mut why)) = window_channels();
    let window = task.host.attach(HostNow { wall_seconds: 1 }).unwrap().0.window;
    task.windows.insert(window, channels);
    type_after(&mut task.host, window, hi, 1);
    let event = WindowEvent::Connected {
        connected: false,
        apart: false,
    };
    task.send(HostOutput {
        windows: vec![(window, event); WINDOW_EVENTS + 1],
        ..HostOutput::default()
    });
    assert!(task.windows.is_empty(), "the window fell behind, and is detached");
    assert_eq!(why.try_recv(), Ok(WindowGone::FellBehind), "and told so");
    let result = the_step_of(connection.try_recv().expect("the session's result"));
    assert!(
        matches!(result.payload.0.as_slice(), [Primitive::Insert { after: Some(after), text, .. }] if *after == hi && text == "!"),
        "the \"!\" typed after \"Hi\": {result:?}"
    );
    assert!(
        matches!(connection.try_recv(), Ok(ConnectionEvent::Locks(locks)) if locks.entries.len() == 1),
        "then its release (Taiga #1060)"
    );
    assert_eq!(connection.try_recv(), Err(TryRecvError::Empty));
    // The window, closed, asks to be detached once more: nothing is made.
    task.serve_window(WindowRequest::Detach(window));
    assert!(task.windows.is_empty());
    assert_eq!(connection.try_recv(), Err(TryRecvError::Empty));
    drop(kept_open);
    let _ = std::fs::remove_dir_all(&path);
}

/// The task's timer wakes at a deadline, and a second later at most, so that a clock set back holds no session up for
/// longer; at once for a deadline passed, and never without one.
#[tokio::test(start_paused = true)]
async fn the_timer_wakes_at_a_deadline_a_second_later_at_most_and_never_without_one() {
    let started = tokio::time::Instant::now();
    let in_an_hour = HostNow {
        wall_seconds: WallClock::SYSTEM.now().wall_seconds + 3600,
    };
    wake_at(Some(in_an_hour), WallClock::SYSTEM).await;
    assert_eq!(started.elapsed(), std::time::Duration::from_secs(1));
    wake_at(Some(HostNow { wall_seconds: 0 }), WallClock::SYSTEM).await;
    assert_eq!(
        started.elapsed(),
        std::time::Duration::from_secs(1),
        "a deadline passed wakes at once"
    );
    let never = tokio::time::timeout(std::time::Duration::from_secs(3600), wake_at(None, WallClock::SYSTEM)).await;
    assert!(never.is_err(), "no deadline, no waking");
}

/// Taiga #1053 over #1059's path: a step another device's connection brings in a frame of steps reaches every
/// window as a text event, placed after a character the window holds, with no cause.
#[test]
fn a_step_a_connection_brings_reaches_a_window_as_a_text_event() {
    let path = std::env::temp_dir()
        .join("claudia-server-unit")
        .join(format!("{}-connection-text", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let mut replica = Replica::new(OpeningId::from_random(3));
    let created = replica
        .create(AuthorId(3), 0, insert(None, &PARAGRAPH_BREAK.to_string()), &AllowAll)
        .expect("an empty replica creates")
        .clone();
    let mut peer = Replica::new(OpeningId::from_random(9));
    peer.receive(created.clone(), &AllowAll).expect("the creating step");
    let store = replica.store().clone();
    let (host, _) = crate::signed_in::open_host(
        "Ana",
        DocumentFolder::open(&path, path.join("Letter.claudia")).expect("the folder opens"),
        &Settings::default(),
        HostNow { wall_seconds: 0 },
        |_| Ok(store),
    )
    .expect("the document opens");
    let mut task = HostTask::new(host, WallClock::SYSTEM);
    let (channels, (mut window_events, _why)) = window_channels();
    let window = task.host.attach(HostNow { wall_seconds: 0 }).unwrap().0.window;
    task.windows.insert(window, channels);
    let (connection_events, _connection) = mpsc::channel(4);
    let (answer, mut answered) = oneshot::channel();
    task.serve_connection(ConnectionRequest::Attach {
        to: crate::host::ToPeer::SOME,
        events: connection_events,
        answer,
    });
    let (connection, _) = answered.try_recv().expect("attached at once");
    let step = peer
        .make(AuthorId(9), 0, insert(Some(created.id), "Ho"), &AllowAll)
        .expect("nothing holds it")
        .clone();
    let (answer, mut have) = oneshot::channel();
    task.serve_connection(ConnectionRequest::Steps {
        connection,
        steps: vec![SealedStep::seal(&step)],
        answer,
    });
    task.take_one_step();
    assert!(matches!(have.try_recv(), Ok(Ok(_))), "the frame is taken in");
    let event = window_events.try_recv().expect("a text event");
    assert_eq!(
        event,
        WindowEvent::Text {
            cause: None,
            operations: vec![ShownTextOperation::Insert {
                after: Some(WindowCharId::Real(created.id)),
                chunk: ShownChunk {
                    first: WindowCharId::Real(step.id),
                    text: "Ho".to_owned(),
                },
            }],
        }
    );
    let _ = std::fs::remove_dir_all(&path);
}

/// Lock entries from a connection the document host let go are not taken in: the answer is dropped, which closes it.
#[test]
fn lock_entries_from_a_connection_not_attached_are_not_taken_in() {
    let path = std::env::temp_dir()
        .join("claudia-server-unit")
        .join(format!("{}-locks-not-attached", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let mut replica = Replica::new(OpeningId::from_random(3));
    let created = replica
        .create(AuthorId(3), 0, insert(None, &PARAGRAPH_BREAK.to_string()), &AllowAll)
        .expect("an empty replica creates")
        .clone();
    let claim = replica
        .claim(
            AuthorId(3),
            0,
            &Branch::Main,
            vec![claudia_core::replication::DotRange::of(created.id)],
        )
        .expect("nothing holds it")
        .clone();
    let mut store = MemoryStore::default();
    store
        .append(SealedStep::seal(&created))
        .expect("a store in memory takes it");
    let (host, _) = crate::signed_in::open_host(
        "Ana",
        DocumentFolder::open(&path, path.join("Letter.claudia")).expect("the folder opens"),
        &Settings::default(),
        HostNow { wall_seconds: 0 },
        |_| Ok(store),
    )
    .expect("the document opens");
    let mut task = HostTask::new(host, WallClock::SYSTEM);
    let (answer, mut answered) = oneshot::channel();
    task.serve_connection(ConnectionRequest::Locks {
        connection: ConnectionKey(7),
        locks: LockEntries {
            entries: vec![SealedLock::seal(&claim)],
            floor: None,
        },
        answer,
    });
    assert!(answered.try_recv().is_err(), "dropped");
    assert!(!task.host.have().locks.contains(claim.id), "not taken in");
    let _ = std::fs::remove_dir_all(&path);
}

/// A connection the document host let go while it was being caught up: how far that went is forgotten, so it would begin again for ever. The
/// answer is dropped, which closes it.
#[test]
fn a_connection_not_attached_is_given_no_catch_up() {
    let (path, mut task, _) = on_hi("catch-up-not-attached");
    let (answer, mut answered) = oneshot::channel();
    task.serve_connection(ConnectionRequest::CatchUp {
        connection: ConnectionKey(7),
        theirs: crate::host::Have::default(),
        sent: 200,
        answer,
    });
    assert_eq!(answered.try_recv(), Err(oneshot::error::TryRecvError::Closed));
    let _ = std::fs::remove_dir_all(&path);
}

/// A store in memory whose lock entries cannot be written.
#[derive(Debug)]
struct LocksFail(MemoryStore);

/// The failure of [`LocksFail`].
#[derive(Debug)]
struct LockFailed;

impl std::fmt::Display for LockFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the lock entry could not be written")
    }
}

impl std::error::Error for LockFailed {}

/// What the store in memory, which cannot fail, gave.
fn kept<T>(result: Result<T, std::convert::Infallible>) -> T {
    match result {
        Ok(value) => value,
    }
}

impl Store for LocksFail {
    type Error = LockFailed;

    fn append(&mut self, step: SealedStep) -> Result<(), LockFailed> {
        kept(self.0.append(step));
        Ok(())
    }
    fn step(&self, id: Dot) -> Result<Option<SealedStep>, LockFailed> {
        Ok(kept(self.0.step(id)))
    }
    fn missing_from(&self, version_vector: &VersionVector) -> Result<Vec<SealedStep>, LockFailed> {
        Ok(kept(self.0.missing_from(version_vector)))
    }
    fn add_opening(&mut self, record: SealedOpening) -> Result<(), LockFailed> {
        kept(self.0.add_opening(record));
        Ok(())
    }
    fn opening(&self, id: OpeningId) -> Result<Option<SealedOpening>, LockFailed> {
        Ok(kept(self.0.opening(id)))
    }
    fn openings(&self) -> Result<Vec<SealedOpening>, LockFailed> {
        Ok(kept(self.0.openings()))
    }
    fn take_back(&mut self, back: &TakeBack) -> Result<(), LockFailed> {
        kept(self.0.take_back(back));
        Ok(())
    }
    fn put_blob(&mut self, address: BlobAddress, bytes: &[u8]) -> Result<(), LockFailed> {
        kept(self.0.put_blob(address, bytes));
        Ok(())
    }
    fn blob(&self, address: &BlobAddress) -> Result<Option<Vec<u8>>, LockFailed> {
        Ok(kept(self.0.blob(address)))
    }
    fn append_lock(&mut self, _entry: SealedLock) -> Result<(), LockFailed> {
        Err(LockFailed)
    }
    fn locks(&self) -> Result<Vec<SealedLock>, LockFailed> {
        Ok(kept(self.0.locks()))
    }

    fn lock(&self, id: Dot) -> Result<Option<SealedLock>, LockFailed> {
        Ok(kept(self.0.lock(id)))
    }
    fn prune_locks(&mut self, pruned: &[Dot], floor: &[u8]) -> Result<(), LockFailed> {
        kept(self.0.prune_locks(pruned, floor));
        Ok(())
    }
    fn lock_floor(&self) -> Result<Option<Vec<u8>>, LockFailed> {
        Ok(kept(self.0.lock_floor()))
    }
    fn add_people_record(&mut self, record: SealedPeopleRecord) -> Result<bool, LockFailed> {
        Ok(kept(self.0.add_people_record(record)))
    }
    fn add_key_slot(&mut self, slot: SealedKeySlot) -> Result<bool, LockFailed> {
        Ok(kept(self.0.add_key_slot(slot)))
    }
    fn drop_key_slots(&mut self, dropped: &[DroppedKeySlot]) -> Result<(), LockFailed> {
        kept(self.0.drop_key_slots(dropped));
        Ok(())
    }
    fn add_epoch_keys(&mut self, keys: SealedEpochKeys) -> Result<bool, LockFailed> {
        Ok(kept(self.0.add_epoch_keys(keys)))
    }

    fn forget_epoch_keys(&mut self, forgotten: &[EpochKeysHash]) -> Result<(), LockFailed> {
        kept(self.0.forget_epoch_keys(forgotten));
        Ok(())
    }

    fn drop_for_good(&mut self, dropped: &[DroppedForGood]) -> Result<(), LockFailed> {
        kept(self.0.drop_for_good(dropped));
        Ok(())
    }

    fn dropped(&self) -> Result<Vec<DroppedForGood>, LockFailed> {
        Ok(kept(self.0.dropped()))
    }

    fn set_cover(&mut self, cover: &CoverLine) -> Result<(), LockFailed> {
        kept(self.0.set_cover(cover));
        Ok(())
    }

    fn cover(&self) -> Result<Option<CoverLine>, LockFailed> {
        Ok(kept(self.0.cover()))
    }

    fn people(&self) -> Result<KeptPeople, LockFailed> {
        Ok(kept(self.0.people()))
    }
    fn use_session_of(&mut self, author: AuthorId) -> Result<(), LockFailed> {
        kept(self.0.use_session_of(author));
        Ok(())
    }
    fn save_session(&mut self, sealed: &[u8]) -> Result<(), LockFailed> {
        kept(self.0.save_session(sealed));
        Ok(())
    }
    fn session(&self) -> Result<Option<Vec<u8>>, LockFailed> {
        Ok(kept(self.0.session()))
    }
    fn clear_session(&mut self) -> Result<(), LockFailed> {
        kept(self.0.clear_session());
        Ok(())
    }
}

/// A store that fails while recovering closes the document before anything is served (D3093, D3095): a window's
/// request sent before the document host opened gets no answer, and both openings stay on the list.
#[tokio::test]
async fn a_store_that_fails_while_recovering_closes_the_document_before_serving_anything() {
    let path = std::env::temp_dir()
        .join("claudia-server-unit")
        .join(format!("{}-recovery-fails", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    // An opening that crashed in a lock session on "Hi": its session is saved, its claim stored.
    let mut crashed = DocumentFolder::open(&path, path.join("Letter.claudia")).expect("the folder opens");
    crashed.opens().expect("the list is written");
    let ana = crate::signed_in::author_called("Ana");
    crashed.signed_in(ana).expect("the list is written");
    let mut replica = Replica::new(crashed.opening());
    let created = replica
        .create(AuthorId(3), 0, insert(None, &PARAGRAPH_BREAK.to_string()), &AllowAll)
        .expect("an empty replica creates")
        .id;
    replica
        .make(AuthorId(3), 0, insert(Some(created), "Hi"), &AllowAll)
        .expect("nothing holds it");
    replica.use_session_of(ana).expect("a store in memory takes it");
    replica
        .begin_session(ana, 0, &Branch::Main, Key::of_document("body"), 0..2, 2)
        .expect("the session begins");
    let store = LocksFail(replica.store().clone());
    let (windows, windows_requests) = mpsc::unbounded_channel();
    let (_connections, connections_requests) = mpsc::channel(1);
    let (_presence, presence_requests) = mpsc::channel(1);
    let (_stopping, stopping) = watch::channel(false);
    let (answer, answered) = oneshot::channel();
    windows
        .send(WindowRequest::Overview { answer })
        .expect("the document host takes requests");
    let folder = path.clone();
    let open = move || {
        crate::signed_in::open_host(
            "Ana",
            DocumentFolder::open(&folder, folder.join("Letter.claudia"))?,
            &Settings::default(),
            HostNow { wall_seconds: 0 },
            |_| Ok(store),
        )
    };
    let requests = HostRequests {
        windows: windows_requests,
        connections: connections_requests,
        presence: presence_requests,
        stopping,
    };
    // Bounded, so that a document host that serves after all fails the test rather than holding it up.
    let end = tokio::time::timeout(
        std::time::Duration::from_secs(10),
        serve(open, requests, WallClock::SYSTEM),
    )
    .await;
    let listed = DocumentFolder::open(&path, path.join("Letter.claudia"))
        .expect("the folder opens")
        .not_closed_cleanly()
        .len();
    let _ = std::fs::remove_dir_all(&path);
    assert_eq!(end.ok(), Some(HostEnd::StoreFailed), "the document host ends at once");
    assert!(answered.await.is_err(), "the window's request is dropped unanswered");
    assert_eq!(
        listed, 2,
        "the crashed opening and the one that failed while recovering"
    );
}

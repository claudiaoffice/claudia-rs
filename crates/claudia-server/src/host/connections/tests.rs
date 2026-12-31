use claudia_core::replication::{AllowAll, AuthorId, OpeningId, Primitives, Replica};
use claudia_core::storage::MemoryStore;
use tokio::sync::mpsc::error::TryRecvError;

use super::*;
use crate::host::{HostNow, WindowEvent};
use crate::program::{DocumentFolder, Settings};

/// A folder of its own for one test, deleted when the test ends.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir()
            .join("claudia-server-tests")
            .join(format!("{}-channels-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    fn host(&self) -> DocumentHost<MemoryStore> {
        let folder = DocumentFolder::open(&self.0, self.0.join("Letter.claudia")).unwrap();
        let now = HostNow { wall_seconds: 0 };
        crate::signed_in::open_host("Ana", folder, &Settings::default(), now, |_| Ok(MemoryStore::default()))
            .unwrap()
            .0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Two steps another device made, the creating step first.
fn steps() -> [SealedStep; 2] {
    let mut other = Replica::new(OpeningId::from_random(77));
    let author = AuthorId(7);
    let creating = SealedStep::seal(other.create(author, 0, Primitives::default(), &AllowAll).unwrap());
    let next = SealedStep::seal(other.make(author, 0, Primitives::default(), &AllowAll).unwrap());
    [creating, next]
}

/// A connection attached to `host` through `channels` and subscribed, with a channel of events holding `room`.
fn subscribed(
    channels: &mut ConnectionChannels,
    host: &mut DocumentHost<MemoryStore>,
    room: usize,
) -> (ConnectionKey, mpsc::Receiver<ConnectionEvent>) {
    let (events, receiver) = mpsc::channel(room);
    let (answer, mut answered) = oneshot::channel();
    channels.serve(
        host,
        ConnectionRequest::Attach {
            to: crate::host::ToPeer::SOME,
            events,
            answer,
        },
    );
    let (connection, theirs) = answered.try_recv().unwrap();
    let (answer, _answered) = oneshot::channel();
    channels.serve(
        host,
        ConnectionRequest::CatchUp {
            connection,
            theirs,
            sent: 0,
            answer,
        },
    );
    (connection, receiver)
}

/// D3081: a connection that lets its channel fill has fallen behind; it is dropped, its channel closed, so that it
/// connects again and catches up.
#[test]
fn a_connection_that_falls_behind_is_dropped_and_its_channel_closed() {
    let scratch = Scratch::new("behind");
    let mut host = scratch.host();
    let mut channels = ConnectionChannels::default();
    let (_, mut receiver) = subscribed(&mut channels, &mut host, 1);
    let [creating, next] = steps();
    channels.serve(&mut host, ConnectionRequest::Receive(creating.clone()));
    channels.serve(&mut host, ConnectionRequest::Receive(next));
    assert_eq!(receiver.try_recv(), Ok(ConnectionEvent::Steps(vec![creating])));
    assert_eq!(receiver.try_recv(), Err(TryRecvError::Disconnected));
}

#[test]
fn a_connection_that_closed_is_sent_nothing_more() {
    let scratch = Scratch::new("closed");
    let mut host = scratch.host();
    let mut channels = ConnectionChannels::default();
    let (connection, mut receiver) = subscribed(&mut channels, &mut host, 4);
    channels.serve(&mut host, ConnectionRequest::Closed(connection));
    assert_eq!(receiver.try_recv(), Err(TryRecvError::Disconnected));
}

/// A connection that closed before caught up, without its `Closed` reaching the document host (its channel was
/// full), is forgotten when the next connection attaches: neither its entry nor its channel stays for good.
#[test]
fn a_connection_that_closed_unsaid_before_caught_up_leaves_no_entry() {
    let scratch = Scratch::new("unsaid");
    let mut host = scratch.host();
    let mut channels = ConnectionChannels::default();
    let (events, receiver) = mpsc::channel(4);
    let (answer, mut answered) = oneshot::channel();
    channels.serve(
        &mut host,
        ConnectionRequest::Attach {
            to: crate::host::ToPeer::SOME,
            events,
            answer,
        },
    );
    let (gone, _) = answered.try_recv().unwrap();
    drop(receiver);
    assert_eq!(host.attached_connections(), 1);
    let (kept, _receiver) = subscribed(&mut channels, &mut host, 4);
    assert_eq!(host.attached_connections(), 1);
    assert_eq!(host.first_haves(gone), None);
    assert!(channels.events.contains_key(&kept));
    assert!(!channels.events.contains_key(&gone));
}

/// `steps` from `connection`, queued to be taken in.
fn steps_from(
    channels: &mut ConnectionChannels,
    host: &mut DocumentHost<MemoryStore>,
    connection: ConnectionKey,
    steps: Vec<SealedStep>,
) -> oneshot::Receiver<Result<Have, StepRefusal>> {
    let (answer, answered) = oneshot::channel();
    channels.serve(
        host,
        ConnectionRequest::Steps {
            connection,
            steps,
            answer,
        },
    );
    answered
}

/// D3163: what a connection brought that waits is dropped when it closes, with its frames not taken in yet; the
/// connections that brought one of those steps again are asked anew.
#[test]
fn a_connection_that_closes_leaves_nothing_waiting_and_the_others_that_brought_it_are_asked_anew() {
    let scratch = Scratch::new("closes-waiting");
    let mut host = scratch.host();
    let mut channels = ConnectionChannels::default();
    let (ana, _ana_events) = subscribed(&mut channels, &mut host, 4);
    let (ben, mut ben_events) = subscribed(&mut channels, &mut host, 4);
    let [_, next] = steps();
    let _taken = steps_from(&mut channels, &mut host, ana, vec![next.clone()]);
    channels.take_one_step(&mut host);
    let _again = steps_from(&mut channels, &mut host, ben, vec![next.clone()]);
    channels.take_one_step(&mut host);
    let _queued = steps_from(&mut channels, &mut host, ana, vec![next.clone()]);

    channels.serve(&mut host, ConnectionRequest::Closed(ana));

    assert!(!channels.has_incoming(), "its frames are not taken in");
    assert_eq!(host.waiting_steps(), 0);
    assert_eq!(ben_events.try_recv(), Ok(ConnectionEvent::AskAnew(Have::default())));
}

#[test]
fn a_connection_asked_anew_whose_channel_is_full_is_dropped() {
    let scratch = Scratch::new("asked-full");
    let mut host = scratch.host();
    let mut channels = ConnectionChannels::default();
    let (ana, _ana_events) = subscribed(&mut channels, &mut host, 4);
    let (ben, mut ben_events) = subscribed(&mut channels, &mut host, 1);
    let [_, next] = steps();
    let _taken = steps_from(&mut channels, &mut host, ana, vec![next.clone()]);
    channels.take_one_step(&mut host);
    let _again = steps_from(&mut channels, &mut host, ben, vec![next]);
    channels.take_one_step(&mut host);
    // Ben has fallen behind: its channel of one is full.
    channels.events[&ben]
        .try_send(ConnectionEvent::Steps(Vec::new()))
        .unwrap();

    channels.serve(&mut host, ConnectionRequest::Closed(ana));

    assert!(!channels.events.contains_key(&ben));
    assert_eq!(host.attached_connections(), 0);
    assert_eq!(ben_events.try_recv(), Ok(ConnectionEvent::Steps(Vec::new())));
    assert_eq!(ben_events.try_recv(), Err(TryRecvError::Disconnected));
}

#[test]
fn a_connection_that_stopped_waiting_to_attach_is_forgotten() {
    let scratch = Scratch::new("stopped-waiting");
    let mut host = scratch.host();
    let mut channels = ConnectionChannels::default();
    let (events, _receiver) = mpsc::channel(4);
    let (answer, answered) = oneshot::channel();
    drop(answered);
    channels.serve(
        &mut host,
        ConnectionRequest::Attach {
            to: crate::host::ToPeer::SOME,
            events,
            answer,
        },
    );
    assert_eq!(host.attached_connections(), 0);
    assert!(channels.events.is_empty());
}

/// Found in review: a frame in flight from a connection dropped for falling behind must not be taken in, or its
/// steps would wait in a buffer share of no connection, for good.
#[test]
fn a_frame_from_a_connection_dropped_for_falling_behind_is_not_taken_in() {
    let scratch = Scratch::new("frame-after-drop");
    let mut host = scratch.host();
    let mut channels = ConnectionChannels::default();
    let (behind, _events) = subscribed(&mut channels, &mut host, 1);
    let [creating, next] = steps();
    let mut other = Replica::new(OpeningId::from_random(77));
    let author = AuthorId(7);
    other.create(author, 0, Primitives::default(), &AllowAll).unwrap();
    for _ in 0..2 {
        other.make(author, 0, Primitives::default(), &AllowAll).unwrap();
    }
    // The other device's fourth step, which waits here for its third.
    let waiting = SealedStep::seal(other.make(author, 0, Primitives::default(), &AllowAll).unwrap());
    channels.serve(&mut host, ConnectionRequest::Receive(creating));
    // Dropped for falling behind: its channel of one is full when the next step is passed on.
    channels.serve(&mut host, ConnectionRequest::Receive(next));
    assert!(!channels.events.contains_key(&behind));

    let mut answered = steps_from(&mut channels, &mut host, behind, vec![waiting]);

    assert!(!channels.has_incoming(), "its frame is not taken in");
    assert!(answered.try_recv().is_err(), "its answer is dropped");
    assert_eq!(host.waiting_steps(), 0);
}

/// D3164: the last connection caught up closes: each window is told at once that the device is not connected.
#[test]
fn the_windows_are_told_at_once_when_the_last_connection_caught_up_closes() {
    let scratch = Scratch::new("closed-told");
    let mut host = scratch.host();
    let (attached, _) = host.attach(HostNow { wall_seconds: 0 }).unwrap();
    let mut channels = ConnectionChannels::default();
    let (connection, _receiver) = subscribed(&mut channels, &mut host, 8);
    let caught_up = channels.serve(&mut host, ConnectionRequest::CaughtUpReceived(connection));
    let connected = WindowEvent::Connected {
        connected: true,
        apart: false,
    };
    assert!(caught_up.windows.contains(&(attached.window, connected)));
    let closed = channels.serve(&mut host, ConnectionRequest::Closed(connection));
    let sent = channels.send(&mut host, closed);
    let gone = WindowEvent::Connected {
        connected: false,
        apart: false,
    };
    let told: Vec<_> = sent
        .windows
        .iter()
        .filter(|(_, event)| matches!(event, WindowEvent::Connected { .. }))
        .collect();
    assert_eq!(told, [&(attached.window, gone)]);
}

#[test]
fn a_connection_brought_what_only_the_other_end_had() {
    let mut ours = Replica::new(OpeningId::from_random(1));
    let created = ours
        .create(AuthorId(7), 0, Primitives::default(), &AllowAll)
        .unwrap()
        .clone();
    let mut theirs = Replica::new(OpeningId::from_random(2));
    theirs.receive(created.clone(), &AllowAll).unwrap();
    let [here, there] = [&mut ours, &mut theirs].map(|replica| {
        let made = replica.make(AuthorId(7), 0, Primitives::default(), &AllowAll);
        made.unwrap().id
    });
    let have = |replica: &Replica<MemoryStore>| Have {
        steps: replica.history().version_vector().clone(),
        ..Have::default()
    };
    let first = FirstHaves {
        ours: have(&ours),
        theirs: have(&theirs),
    };
    assert_eq!(
        [created.id, here, there].map(|step| first.brought(step)),
        [false, false, true]
    );
}

/// Else a device whose clock is set off would keep what comes from others by another time than what is made on it.
#[test]
fn the_core_is_told_the_time_from_the_clock_given() {
    let clock = WallClock::set_off(-3_600);
    assert_eq!(ConnectionChannels::reading(clock).clock, clock);
}

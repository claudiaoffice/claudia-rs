use std::collections::BTreeMap;

use claudia_core::replication::{
    AllowAll, AuthorId, Dot, Key, LockKind, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica,
};

use claudia_core::replication::Step;
use claudia_core::storage::{MemoryStore, SealedStep};
use tokio::sync::mpsc::error::TryRecvError;

use super::*;
use crate::program::DocumentFolder;

fn insert(after: Option<Dot>, text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("text"),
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
    let host = DocumentHost::open(DocumentFolder::open(&path).expect("the folder opens"), |_| Ok(store))
        .expect("the document opens");
    let task = HostTask {
        host,
        windows: BTreeMap::new(),
        connections: ConnectionChannels::default(),
    };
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
    task.serve_connection(ConnectionRequest::Attach { events, answer });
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

/// Taiga #1059: the result of a lock session, made here, goes to every connection subscribed, sealed as stored, and
/// the claim and release it made do not (Taiga #1060 sends those).
#[test]
fn a_lock_sessions_result_reaches_a_connection() {
    let (path, mut task, hi) = on_hi("result-reaches");
    let mut connection = subscribed(&mut task);
    let (channels, _kept_open) = window_channels();
    let window = task.host.attach().window;
    task.windows.insert(window, channels);
    let typed = type_after(&mut task.host, window, hi, 1);
    task.send(typed);
    assert_eq!(
        connection.try_recv(),
        Err(TryRecvError::Empty),
        "nothing is made while the session is live"
    );
    task.serve_window(WindowRequest::Detach(window));
    let result = the_step_of(connection.try_recv().expect("the session's result"));
    assert!(
        matches!(result.payload.0.as_slice(), [Primitive::Insert { after: Some(after), text, .. }] if *after == hi && text == "!"),
        "the \"!\" typed after \"Hi\": {result:?}"
    );
    assert_eq!(
        connection.try_recv(),
        Err(TryRecvError::Empty),
        "no lock entry goes out"
    );
    let _ = std::fs::remove_dir_all(&path);
}

/// Taiga #1059: closing the document host ends the live session, and its result goes to the connections as well.
#[test]
fn what_closing_makes_reaches_a_connection() {
    let (path, mut task, hi) = on_hi("closing-reaches");
    let mut connection = subscribed(&mut task);
    let window = task.host.attach().window;
    type_after(&mut task.host, window, hi, 1);
    let HostTask { host, connections, .. } = task;
    let closed = host.close(HostNow { wall_seconds: 2 });
    connections.send_last(closed.connections);
    let result = the_step_of(connection.try_recv().expect("the session's result"));
    assert!(
        matches!(result.payload.0.as_slice(), [Primitive::Insert { after: Some(after), text, .. }] if *after == hi && text == "!"),
        "the \"!\" typed after \"Hi\": {result:?}"
    );
    let _ = std::fs::remove_dir_all(&path);
}

/// A window falls behind while its session is live: it is detached, its session ends, and the result and the release
/// that made come out with what is to go to the connections, not only to the windows.
#[test]
fn a_window_that_fell_behind_is_detached_and_what_ending_its_session_made_is_handed_out() {
    let (path, mut task, hi) = on_hi("fell-behind");
    let (channels, (kept_open, mut why)) = window_channels();
    let window = task.host.attach().window;
    task.windows.insert(window, channels);
    type_after(&mut task.host, window, hi, 1);
    let event = WindowEvent::Connected {
        connected: false,
        apart: false,
    };
    let made = task.deliver(HostOutput {
        windows: vec![(window, event); WINDOW_EVENTS + 1],
        ..HostOutput::default()
    });
    assert!(task.windows.is_empty(), "the window fell behind, and is detached");
    assert_eq!(why.try_recv(), Ok(WindowGone::FellBehind), "and told so");
    assert!(
        matches!(made.as_slice(), [MadeHere::Step(_), MadeHere::Lock(release)] if matches!(release.kind, LockKind::Release { .. })),
        "{made:?}"
    );
    // The window, closed, asks to be detached once more: nothing is made.
    task.serve_window(WindowRequest::Detach(window));
    assert!(task.windows.is_empty());
    drop(kept_open);
    let _ = std::fs::remove_dir_all(&path);
}

/// The task's timer wakes at a deadline, and a second later at most, so that a clock set back holds no session up for
/// longer; at once for a deadline passed, and never without one.
#[tokio::test(start_paused = true)]
async fn the_timer_wakes_at_a_deadline_a_second_later_at_most_and_never_without_one() {
    let started = tokio::time::Instant::now();
    let in_an_hour = HostNow {
        wall_seconds: now().wall_seconds + 3600,
    };
    wake_at(Some(in_an_hour)).await;
    assert_eq!(started.elapsed(), std::time::Duration::from_secs(1));
    wake_at(Some(HostNow { wall_seconds: 0 })).await;
    assert_eq!(
        started.elapsed(),
        std::time::Duration::from_secs(1),
        "a deadline passed wakes at once"
    );
    let never = tokio::time::timeout(std::time::Duration::from_secs(3600), wake_at(None)).await;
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
    let host = DocumentHost::open(DocumentFolder::open(&path).expect("the folder opens"), |_| Ok(store))
        .expect("the document opens");
    let mut task = HostTask {
        host,
        windows: BTreeMap::new(),
        connections: ConnectionChannels::default(),
    };
    let (channels, (mut window_events, _why)) = window_channels();
    let window = task.host.attach().window;
    task.windows.insert(window, channels);
    let (connection_events, _connection) = mpsc::channel(4);
    let (answer, mut answered) = oneshot::channel();
    task.serve_connection(ConnectionRequest::Attach {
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

use claudia_core::replication::{AllowAll, AuthorId, OpeningId, Primitives, Replica};
use claudia_core::storage::MemoryStore;
use tokio::sync::mpsc::error::TryRecvError;

use super::*;
use crate::program::DocumentFolder;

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
        DocumentHost::open(DocumentFolder::open(&self.0).unwrap(), |_| Ok(MemoryStore::default())).unwrap()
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
    channels.serve(host, ConnectionRequest::Attach { events, answer });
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
    channels.serve(&mut host, ConnectionRequest::Attach { events, answer });
    let (gone, _) = answered.try_recv().unwrap();
    drop(receiver);
    assert_eq!(host.attached_connections(), 1);
    let (kept, _receiver) = subscribed(&mut channels, &mut host, 4);
    assert_eq!(host.attached_connections(), 1);
    assert_eq!(host.first_haves(gone), None);
    assert!(channels.events.contains_key(&kept));
    assert!(!channels.events.contains_key(&gone));
}

#[test]
fn a_connection_that_stopped_waiting_to_attach_is_forgotten() {
    let scratch = Scratch::new("stopped-waiting");
    let mut host = scratch.host();
    let mut channels = ConnectionChannels::default();
    let (events, _receiver) = mpsc::channel(4);
    let (answer, answered) = oneshot::channel();
    drop(answered);
    channels.serve(&mut host, ConnectionRequest::Attach { events, answer });
    assert_eq!(host.attached_connections(), 0);
    assert!(channels.events.is_empty());
}

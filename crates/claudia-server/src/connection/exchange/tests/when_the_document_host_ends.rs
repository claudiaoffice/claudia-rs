//! A connection and its document host, when either ends: the program stops, or the connection closes.

use super::*;

#[tokio::test]
async fn a_connection_whose_document_host_ended_before_it_attached_closes_stopping() {
    let (requests, served) = mpsc::channel(4);
    drop(served);
    let (ours, _theirs) = duplex(64);
    let bytes = NetworkBytes::new(ours);
    let seen = bytes.seen();
    let (queue, _queued) = mpsc::channel(4);
    let attached = Exchange::attach(
        ConnectionSender::of(requests, mpsc::channel(4).0),
        crate::host::ToPeer::SOME,
        Incoming::new(bytes, seen),
        queue,
    )
    .await;
    assert_eq!(attached.err(), Some(Ended::Closed(ClosingReason::Stopping)));
}

#[tokio::test]
async fn a_listener_whose_program_stops_closes_stopping() {
    let scratch = Scratch::new("stopping");
    let documents = scratch.documents(&[]);
    documents.stop().await;
    let (mut other, ended) = listening(documents);
    other.preambles(ConnectionEnd::Dialler).await;
    other.say_hello(LETTER, [9; 8], vec![STEP_FORMAT]).await;
    assert_eq!(other.message().await, Message::Closing(ClosingReason::Stopping));
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Stopping));
}

/// A connection that ends, however it ends, tells its document host, which forgets it at once.
#[tokio::test]
async fn a_connection_that_ends_tells_its_document_host() {
    let (requests, mut served) = mpsc::channel(4);
    let (ours, _theirs) = duplex(64);
    let bytes = NetworkBytes::new(ours);
    let seen = bytes.seen();
    let (queue, _queued) = mpsc::channel(4);
    let attaching = tokio::spawn(async move {
        let attached = Exchange::attach(
            ConnectionSender::of(requests, mpsc::channel(4).0),
            crate::host::ToPeer::SOME,
            Incoming::new(bytes, seen),
            queue,
        )
        .await;
        attached.is_ok()
    });
    let Some(crate::host::ConnectionRequest::Attach { answer, .. }) = served.recv().await else {
        panic!("an attach first");
    };
    answer.send((ConnectionKey::of(7), Have::default())).unwrap();
    let Some(crate::host::ConnectionRequest::PeopleHere { answer }) = served.recv().await else {
        panic!("then which people records and key slots are here");
    };
    answer.send(PeopleHave::default()).unwrap();
    assert!(attaching.await.unwrap());
    let closed = served.recv().await;
    assert!(
        matches!(closed, Some(crate::host::ConnectionRequest::Closed(key)) if key == ConnectionKey::of(7)),
        "{closed:?}"
    );
}

#[tokio::test]
async fn a_connections_way_to_its_document_host_says_when_the_document_host_has_ended() {
    let scratch = Scratch::new("host-ended");
    let documents = scratch.documents(&[]);
    let host = documents.connect(LETTER).unwrap();
    assert!(!host.is_closed());
    documents.stop().await;
    assert!(host.is_closed());
}

#[tokio::test]
async fn a_connection_whose_program_stops_closes_stopping() {
    let scratch = Scratch::new("stops-later");
    let documents = std::sync::Arc::new(scratch.documents(&[]));
    let (mut other, ended) = listening_on(std::sync::Arc::clone(&documents));
    other.met().await;
    other.write(&Message::Have(have_of(&steps_of_a_peer(0)))).await;
    assert_eq!(other.message().await, Message::CaughtUp);
    documents.stop().await;
    assert_eq!(other.message().await, Message::Closing(ClosingReason::Stopping));
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Stopping));
}

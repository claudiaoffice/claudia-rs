//! The dialling end of a connection against a scripted listener: the hellos as the dialler sees them (D3161, D3165).

use super::*;

/// A connection whose dialling end runs against `documents`, for [`LETTER`], its other end scripted as the listener.
fn dialling(documents: Documents) -> (Scripted, tokio::task::JoinHandle<Ended>) {
    let (ours, theirs) = duplex(1 << 20);
    let (reader, writer) = split(ours);
    let ended = tokio::spawn(async move {
        let kept = KeptConnections::new();
        run(reader, writer, &documents, Side::Dialler { document: letter() }, &kept).await
    });
    let (reader, writer) = split(theirs);
    let scripted = Scripted {
        incoming: Incoming::new(reader),
        writer,
        last_write: tokio::time::Instant::now(),
    };
    (scripted, ended)
}

impl Scripted {
    /// As the listener: reads the dialler's preamble and hello, and sends its preamble.
    async fn listen(&mut self) -> Hello {
        self.writer.write_all(&PREAMBLE).await.unwrap();
        self.incoming.preamble().await.unwrap();
        let Message::Hello(hello) = self.message().await else {
            panic!("a hello first");
        };
        hello
    }
}

/// The listener's writer pings while it waits for the dialler's hello, which may take more than a second (D3165).
#[tokio::test]
async fn the_dialler_passes_over_pings_before_the_listeners_hello() {
    let scratch = Scratch::new("pings-first");
    let (mut other, _ended) = dialling(scratch.documents(&[]));
    assert_eq!(other.listen().await.document, letter());
    other.write(&Message::Ping).await;
    other.write(&Message::Ping).await;
    other.write(&hello_for(letter())).await;
    assert!(matches!(other.message().await, Message::Have(_)));
}

#[tokio::test]
async fn a_listener_that_closes_before_its_hello_ends_the_dialler_with_its_reason() {
    let scratch = Scratch::new("closed-first");
    let (mut other, ended) = dialling(scratch.documents(&[]));
    other.listen().await;
    other.write(&Message::Closing(ClosingReason::NotHere)).await;
    assert_eq!(ended.await.unwrap(), Ended::ClosedByOther(ClosingReason::NotHere));
}

#[tokio::test]
async fn a_hello_for_another_document_or_another_first_frame_is_malformed() {
    let scratch = Scratch::new("other-document");
    for first in [hello_for(memo()), Message::Have(Have::default())] {
        let (mut other, ended) = dialling(scratch.documents(&[]));
        other.listen().await;
        other.write(&first).await;
        assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Malformed));
    }
}

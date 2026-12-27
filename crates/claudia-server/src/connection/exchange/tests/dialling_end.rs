//! The dialling end of a connection against a scripted listener: the hellos as the dialler sees them (D3161, D3165).

use super::*;

/// A connection whose dialling end runs against `documents`, for [`LETTER`], its other end scripted as the listener.
fn dialling(documents: Documents) -> (Scripted, tokio::task::JoinHandle<Ended>) {
    let (ours, theirs) = duplex(1 << 20);
    let (reader, writer) = split(ours);
    let this = this_end(std::sync::Arc::new(documents), KeptConnections::new());
    let side = Side::Dialler {
        document: LETTER,
        device: PLACE,
    };
    let ended = tokio::spawn(async move { run(reader, writer, somewhere(), &this, side).await });
    let (reader, writer) = split(theirs);
    let scripted = Scripted {
        incoming: Incoming::new(reader),
        writer,
        naming: None,
        last_write: tokio::time::Instant::now(),
    };
    (scripted, ended)
}

impl Scripted {
    /// As the listener: reads the dialler's preamble and hello, and sends its preamble.
    async fn listen(&mut self) -> Hello {
        self.preambles(ConnectionEnd::Listener).await;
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
    let hello = other.listen().await;
    assert_eq!(hello.document, other.naming.unwrap().theirs(LETTER));
    other.write(&Message::Ping).await;
    other.write(&Message::Ping).await;
    other.say_hello(LETTER, [9; 8], vec![1]).await;
    assert!(matches!(other.message().await, Message::PeopleHave(_)));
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
    for is_a_hello in [true, false] {
        let (mut other, ended) = dialling(scratch.documents(&[]));
        other.listen().await;
        if is_a_hello {
            other.say_hello(MEMO, [9; 8], vec![1]).await;
        } else {
            other.write(&Message::Have(Have::default())).await;
        }
        assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Malformed));
    }
}

/// Must not break: E18.14. The key risk of naming by tags: somebody who only heard Ana's tag sends it back, and passes for a
/// device that has the document (D3187).
#[tokio::test]
async fn must_not_break_a_listener_that_sends_the_diallers_own_tag_back_is_malformed() {
    let scratch = Scratch::new("tag-back");
    let (mut other, ended) = dialling(scratch.documents(&[]));
    let heard = other.listen().await;
    other.write(&Message::Hello(Hello { device: PLACE, ..heard })).await;
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Malformed));
}

/// Must not break: E18.14. The key risk of dialling an address: another device is there now, and gets the document.
#[tokio::test]
async fn must_not_break_another_device_than_the_place_dialled_gets_nothing() {
    let scratch = Scratch::new("other-device");
    let (mut other, ended) = dialling(scratch.documents(&[]));
    let heard = other.listen().await;
    let hello = Hello {
        device: DeviceId([6; 32]),
        document: other.naming.unwrap().ours(LETTER),
        ..heard
    };
    other.write(&Message::Hello(hello)).await;
    assert_eq!(other.message().await, Message::Closing(ClosingReason::NoPlace));
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::NoPlace));
}

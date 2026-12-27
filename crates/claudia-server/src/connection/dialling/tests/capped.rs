//! The caps on the listener for devices (D3186, Taiga #1131): a connection over either cap is refused with the
//! closing "limit", and a connection gives its room back as it leaves its hello and as it closes.

use claudia_core::storage::STEP_FORMAT;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};

use super::*;
use crate::connection::caps::ListenerCaps;
use crate::connection::link::Incoming;
use crate::connection::wire::{
    ConnectionEnd, DocumentNaming, HELLO_FRAME_LIMIT, Hello, Message, Received, encode, preamble,
};

/// The other end of a connection to the listener, scripted by the test.
struct Other {
    incoming: Incoming<OwnedReadHalf>,
    writer: OwnedWriteHalf,
    /// Whether the listener's preamble was read.
    preamble_read: bool,
}

impl Other {
    /// A connection to `address` that has sent nothing yet.
    async fn open(address: &str) -> Self {
        let (reader, writer) = TcpStream::connect(address).await.unwrap().into_split();
        Self {
            incoming: Incoming::new(reader),
            writer,
            preamble_read: false,
        }
    }

    /// Sends the preamble and a hello for [`LETTER`] from the program run `run`.
    async fn hello(&mut self, run: u8) {
        self.writer.write_all(&preamble(&[7; 32])).await.unwrap();
        let theirs = self.incoming.preamble().await.unwrap();
        self.preamble_read = true;
        let naming = DocumentNaming::new(ConnectionEnd::Dialler, &[7; 32], &theirs);
        let hello = Message::Hello(Hello {
            device: DeviceId([5; 32]),
            document: naming.ours(LETTER),
            program_run: [run; 8],
            step_formats: vec![STEP_FORMAT],
        });
        // A listener that refuses the connection may have closed it already.
        let _ = self.writer.write_all(&encode(&hello)).await;
    }

    /// The first message the listener sends but pings: its hello when it admitted the connection and the hello came,
    /// the closing "limit" when it refused it.
    async fn answer(&mut self) -> Message {
        let answer = async {
            if !self.preamble_read {
                self.incoming.preamble().await.unwrap();
            }
            loop {
                match self.incoming.next_within(HELLO_FRAME_LIMIT).await.unwrap() {
                    Received::Message(Message::Ping) => {}
                    Received::Message(message) => return message,
                    other @ Received::Unknown(_) => panic!("not a message: {other:?}"),
                }
            }
        };
        timeout(Duration::from_secs(10), answer).await.unwrap()
    }
}

fn refusal() -> Message {
    Message::Closing(ClosingReason::Limit)
}

/// Listens on a port of its own with `caps`: its address, and how many connections met.
async fn listening(scratch: &Scratch, caps: ListenerCaps) -> (String, watch::Receiver<KeptCounts>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let kept = KeptConnections::new();
    let counts = kept.counts();
    tokio::spawn(listen(scratch.documents(), kept, listener, caps, DEVICE));
    (address, counts)
}

/// Waits until `met` connections met.
async fn met(counts: &mut watch::Receiver<KeptCounts>, met: u64) {
    let waited = counts.wait_for(|counts| counts.met >= met);
    timeout(Duration::from_secs(10), waited).await.unwrap().unwrap();
}

/// The other end reads the whole refusal, and the listener lets go once that end has closed: a connection dropped at once
/// could take the closing with it.
#[tokio::test]
async fn a_refused_connection_is_let_go_once_the_other_end_closed() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let (mut other, taken) = tokio::join!(Other::open(&address), listener.accept());
    let refusing = tokio::spawn(refuse(taken.unwrap().0));
    // What it sends meanwhile is read, and passed over.
    other.hello(1).await;
    assert_eq!(other.answer().await, refusal());
    drop(other);
    timeout(Duration::from_secs(10), refusing).await.unwrap().unwrap();
}

/// Must not break: E18.9. The key risk of Taiga #1131: anyone who reaches the listener opens connections without
/// end, each held for the 5 s of its hello.
#[tokio::test]
async fn must_not_break_a_connection_over_the_cap_in_their_hello_is_refused_until_one_leaves_its_hello() {
    let scratch = Scratch::new("cap-in-hello");
    let (address, mut counts) = listening(&scratch, ListenerCaps::new(8, 2).unwrap()).await;
    let mut first = Other::open(&address).await;
    let _second = Other::open(&address).await;
    let mut third = Other::open(&address).await;
    assert_eq!(third.answer().await, refusal());
    first.hello(1).await;
    met(&mut counts, 1).await;
    let mut fourth = Other::open(&address).await;
    fourth.hello(4).await;
    assert!(matches!(fourth.answer().await, Message::Hello(_)));
}

/// Must not break: E18.9. The key risk of Taiga #1131: connections that said hello and stay open pile up without end.
#[tokio::test]
async fn must_not_break_a_connection_over_the_cap_on_open_ones_is_refused_until_one_closes() {
    let scratch = Scratch::new("cap-open");
    let (address, mut counts) = listening(&scratch, ListenerCaps::new(2, 2).unwrap()).await;
    let mut first = Other::open(&address).await;
    first.hello(1).await;
    let mut second = Other::open(&address).await;
    second.hello(2).await;
    met(&mut counts, 2).await;
    let mut third = Other::open(&address).await;
    third.hello(3).await;
    assert_eq!(third.answer().await, refusal());
    drop(first);
    // The listener learns of the closing when it reads its end: until then a new connection is still refused.
    let admitted = async {
        loop {
            let mut next = Other::open(&address).await;
            next.hello(4).await;
            if let Message::Hello(_) = next.answer().await {
                return next;
            }
        }
    };
    timeout(Duration::from_secs(10), admitted).await.unwrap();
}

/// A refused connection that stays open holds the listener a second at most; past `REFUSING_AT_ONCE` of them at once,
/// one is dropped without a word.
#[tokio::test]
async fn refused_connections_past_those_refused_at_once_are_dropped_without_the_closing() {
    let scratch = Scratch::new("cap-refusing");
    let (address, _counts) = listening(&scratch, ListenerCaps::new(1, 1).unwrap()).await;
    let _admitted = Other::open(&address).await;
    let mut refused = Vec::new();
    for _ in 0..REFUSING_AT_ONCE {
        let mut other = Other::open(&address).await;
        assert_eq!(other.answer().await, refusal());
        refused.push(other);
    }
    let mut dropped = TcpStream::connect(&address).await.unwrap();
    let mut bytes = Vec::new();
    let read = timeout(Duration::from_secs(10), dropped.read_to_end(&mut bytes))
        .await
        .unwrap();
    // Dropped: its end, or a reset, and no byte.
    assert!(read.is_err() || bytes.is_empty(), "{bytes:?}");
}

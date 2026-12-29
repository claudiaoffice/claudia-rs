//! The caps on the listener for devices (D3186, D3213): a connection over the cap on open ones is refused with the closing
//! "limit", one too many in their hello closes the one longest in it, and a connection gives its room back as it leaves its
//! hello and as it closes.

use std::path::PathBuf;

use claudia_core::replication::{AllowAll, AuthorId, Dot, OpeningId, Primitives, Replica};
use claudia_core::storage::STEP_FORMAT;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::*;
use crate::connection::kept::KeptCounts;
use crate::connection::testing::{PlayedEnd, device_key};
use crate::connection::wire::{ConnectionEnd, HELLO_FRAME_LIMIT, Hello, Received};
use crate::documents::Documents;
use crate::program::{DataFolder, DocumentId};
use tokio::sync::watch;

/// The document of the tests, named by the dot of its creating step.
const LETTER: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x4d),
    counter: 1,
});

/// The number of the scripted device, a place of the one under test.
const PLACE: u8 = 5;

/// A data folder of its own with the document [`LETTER`], deleted when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir()
            .join("claudia-server-tests")
            .join(format!("{}-listening-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let store = crate::claudia_file::open(&path, &LETTER.to_string()).unwrap();
        let mut maker = Replica::open(LETTER.creating_step().opening, store, &AllowAll).unwrap();
        maker.create(AuthorId(7), 0, Primitives::default(), &AllowAll).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The other end of a connection to the listener, scripted by the test, once it is secure.
struct Other {
    played: PlayedEnd,
    /// Whether the listener's preamble was read.
    preamble_read: bool,
}

impl Other {
    /// A secure connection to `address` on which nothing was said yet.
    async fn open(address: &str) -> Self {
        Self::on(TcpStream::connect(address).await.unwrap()).await
    }

    async fn on(stream: TcpStream) -> Self {
        Self {
            played: PlayedEnd::secure(stream, ConnectionEnd::Dialler, &device_key(PLACE)).await,
            preamble_read: false,
        }
    }

    /// Sends the preamble and a hello for [`LETTER`] from the program run `run`.
    async fn hello(&mut self, run: u8) {
        self.played.writer.write_all(&preamble()).await.unwrap();
        self.played.writer.flush().await.unwrap();
        self.hears_the_preamble().await;
        let hello = Message::Hello(Hello {
            document: self.played.naming.ours(LETTER),
            program_run: [run; 8],
            step_formats: vec![STEP_FORMAT],
        });
        // A listener that refuses the connection may have closed it already.
        let _ = self.played.writer.write_all(&encode(&hello)).await;
        let _ = self.played.writer.flush().await;
    }

    async fn hears_the_preamble(&mut self) {
        self.played.incoming.preamble().await.unwrap();
        self.preamble_read = true;
    }

    /// The first message the listener sends but pings: its hello when it admitted the connection and the hello came,
    /// the closing "limit" when it refused it.
    async fn answer(&mut self) -> Message {
        let answer = async {
            if !self.preamble_read {
                self.played.incoming.preamble().await.unwrap();
            }
            loop {
                match self.played.incoming.next_within(HELLO_FRAME_LIMIT).await.unwrap() {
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
    let documents = Arc::new(Documents::new(DataFolder::lock(&scratch.0).unwrap()));
    let this = ThisEnd::knowing(documents, device_key(PLACE).id(), None);
    let counts = this.kept.counts();
    tokio::spawn(listen(this, listener, caps));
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
    let (stream, taken) = tokio::join!(TcpStream::connect(&address), listener.accept());
    let refusing = tokio::spawn(async move { refuse(taken.unwrap().0, &device_key(6)).await });
    let mut other = Other::on(stream.unwrap()).await;
    // What it sends meanwhile is read, and passed over.
    other.hello(1).await;
    assert_eq!(other.answer().await, refusal());
    drop(other);
    timeout(Duration::from_secs(10), refusing).await.unwrap().unwrap();
}

/// Must not break: E18.14. The key risk of Taiga #1131: anyone who reaches the listener opens connections that never say
/// hello, and keeps every honest device out.
#[tokio::test]
async fn must_not_break_connections_that_say_nothing_do_not_keep_an_honest_one_out() {
    let scratch = Scratch::new("cap-in-hello");
    let (address, _counts) = listening(&scratch, ListenerCaps::new(8, 2).unwrap()).await;
    let mut first = Other::open(&address).await;
    // Then it is secure at the listener's end too, which can tell it why it ends.
    first.hears_the_preamble().await;
    let _second = Other::open(&address).await;
    let mut honest = Other::open(&address).await;
    honest.hello(3).await;
    assert!(matches!(honest.answer().await, Message::Hello(_)));
    assert_eq!(
        first.answer().await,
        refusal(),
        "the one longest in its hello made room"
    );
}

/// Must not break: E18.9. The key risk of TLS under the cap: connections that never begin it are in no hello yet, and keep every
/// honest device out. There is nothing to tell them the reason on.
#[tokio::test]
async fn must_not_break_connections_that_never_begin_tls_do_not_keep_an_honest_one_out() {
    let scratch = Scratch::new("cap-in-tls");
    let (address, _counts) = listening(&scratch, ListenerCaps::new(8, 2).unwrap()).await;
    let mut first = TcpStream::connect(&address).await.unwrap();
    let _second = TcpStream::connect(&address).await.unwrap();
    let mut honest = Other::open(&address).await;
    honest.hello(3).await;
    assert!(matches!(honest.answer().await, Message::Hello(_)));
    let ended = timeout(Duration::from_secs(1), first.read(&mut [0; 1])).await;
    assert!(
        matches!(ended, Ok(Ok(0) | Err(_))),
        "made room, long before its 5 s: {ended:?}"
    );
}

/// Must not break: E18.14. The key risk of listening on the network: one address floods the listener, and a device from
/// another doesn't get in. Linux only: there, every address of 127.0.0.0/8 is this computer's.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn must_not_break_a_device_gets_in_while_another_address_floods_the_listener() {
    let scratch = Scratch::new("cap-flood");
    let (address, _counts) = listening(&scratch, ListenerCaps::new(64, 2).unwrap()).await;
    let mut honest = Other::open(&address).await;
    let flood = async |number| {
        let socket = tokio::net::TcpSocket::new_v4().unwrap();
        socket.bind(([127, 0, 0, 66], 0).into()).unwrap();
        let connection = socket.connect(address.parse().unwrap()).await;
        connection.unwrap_or_else(|error| panic!("{number}: {error}"))
    };
    let mut connections = Vec::new();
    for number in 0..20 {
        connections.push(flood(number).await);
    }
    honest.hello(3).await;
    assert!(matches!(honest.answer().await, Message::Hello(_)));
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

/// Whoever connects and is gone at once must not make the others wait.
#[test]
fn only_an_error_of_the_listener_makes_it_wait() {
    use std::io::{Error, ErrorKind};
    let (mut not_taken, now) = (Refusals::default(), Instant::now());
    for kind in [
        ErrorKind::ConnectionAborted,
        ErrorKind::ConnectionReset,
        ErrorKind::ConnectionRefused,
    ] {
        assert_eq!(
            wait_after(&Error::from(kind), &mut not_taken, now),
            Duration::ZERO,
            "{kind:?}"
        );
    }
    let no_file_left = Error::other("too many open files");
    assert_eq!(wait_after(&no_file_left, &mut not_taken, now), DIAL_AGAIN_AFTER);
    let later = now + Duration::from_secs(60);
    assert_eq!(
        not_taken.one_more(later),
        Some(1),
        "only the last was said, and counted"
    );
}

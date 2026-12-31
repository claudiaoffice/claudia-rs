//! The other end of a connection to a device, scripted over a real socket: it says what it has and reads what comes. Every
//! test that plays a device goes through it, so that how two devices meet changes in one place (E18.14).

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::net::SocketAddr;
use std::sync::Arc;

use claudia_encrypt::{DeviceKey, PRIVATE_KEY, dial_securely, listen_securely};
use claudia_server::connection::PING_AFTER;
use claudia_server::connection::wire::{
    ConnectionEnd, DeviceHello, DocumentNaming, FrameReader, Hello, Message, Offer, OfferAnswer, OfferId, OfferedApp,
    OfferedDocument, Received, encode, preamble,
};
use claudia_server::host::PeopleHave;
use claudia_server::places::Places;
use claudia_server::program::DocumentId;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::task::JoinSet;
use tokio::time::timeout;

/// The key of the scripted device, the same in every test.
fn key() -> DeviceKey {
    DeviceKey::of_private(&[5; PRIVATE_KEY]).unwrap()
}

/// The offer a scripted device makes.
const OFFER: OfferId = OfferId([6; 16]);

/// Accepts every offer the device of `places` is made, as a person who trusts everybody, until the set returned is dropped.
pub(crate) fn accepting_everything(places: &Arc<Places>) -> JoinSet<()> {
    let places = Arc::clone(places);
    let mut accepting = JoinSet::new();
    accepting.spawn(async move {
        let mut shown = places.shown();
        loop {
            let asked: Vec<String> = {
                let shown = shown.borrow_and_update();
                let asked = shown.received.iter().filter(|received| received.state == "asked");
                asked.map(|received| received.offer.clone()).collect()
            };
            for offer in asked {
                // It may have been taken back meanwhile.
                let _ = places.answer(offer_of(&offer), true);
            }
            if shown.changed().await.is_err() {
                return;
            }
        }
    });
    accepting
}

/// The offer whose number is `digits`, in hexadecimal.
fn offer_of(digits: &str) -> OfferId {
    let byte = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).unwrap();
    OfferId(std::array::from_fn(|index| byte(index * 2)))
}

/// Bytes both ways, whatever carries them.
pub(crate) trait Bytes: AsyncRead + AsyncWrite + Unpin + Send {}
impl<S: AsyncRead + AsyncWrite + Unpin + Send> Bytes for S {}

/// The other end of a connection, scripted over a real socket: it says what it has and reads what comes.
pub(crate) struct Scripted {
    stream: Box<dyn Bytes>,
    frames: FrameReader,
    /// How it names documents on this connection.
    pub(crate) naming: DocumentNaming,
}

impl Scripted {
    /// The end `end` of the connection on `stream`: secure, the preambles exchanged.
    pub(crate) async fn meet(stream: TcpStream, end: ConnectionEnd) -> Self {
        let secured = match end {
            ConnectionEnd::Dialler => dial_securely(stream, &key()).await,
            ConnectionEnd::Listener => listen_securely(stream, &key()).await,
        }
        .unwrap();
        let mut scripted = Self {
            stream: Box::new(secured.stream),
            frames: FrameReader::default(),
            naming: DocumentNaming::new(end, secured.secret),
        };
        assert!(scripted.writes(&preamble()).await);
        while !scripted.frames.preamble().unwrap() {
            read_more(&mut scripted.stream, &mut scripted.frames).await;
        }
        scripted
    }

    /// Writes `bytes`: whether the device still takes them.
    pub(crate) async fn writes(&mut self, bytes: &[u8]) -> bool {
        self.stream.write_all(bytes).await.is_ok() && self.stream.flush().await.is_ok()
    }

    /// Pings: whether the device is still there.
    pub(crate) async fn pings(&mut self) -> bool {
        self.writes(&encode(&Message::Ping)).await
    }

    /// Becomes a place of the device at `address`, whose person accepts, dials it and says a hello for `document`.
    pub(crate) async fn dial(address: SocketAddr, document: DocumentId) -> Self {
        Self::offer(address, 0, document).await;
        Self::dial_as_known(address, document).await
    }

    /// Dials the device at `address` and says a hello for `document`: as a stranger, unless it is a place already.
    pub(crate) async fn dial_as_known(address: SocketAddr, document: DocumentId) -> Self {
        let stream = TcpStream::connect(address).await.unwrap();
        let mut scripted = Self::meet(stream, ConnectionEnd::Dialler).await;
        scripted.say_hello(document).await;
        scripted
    }

    /// Offers `document` to the device at `address`, whose person accepts, and names it: the place connection.
    pub(crate) async fn offer(address: SocketAddr, port: u16, document: DocumentId) -> Self {
        let stream = TcpStream::connect(address).await.unwrap();
        let mut scripted = Self::meet(stream, ConnectionEnd::Dialler).await;
        let hello = DeviceHello {
            name: "Scripted".to_owned(),
            port,
        };
        scripted.send(&Message::DeviceHello(hello)).await;
        assert!(matches!(scripted.message().await, Message::DeviceHello(_)));
        let offer = Offer {
            offer: OFFER,
            name: String::new(),
            app: OfferedApp::Composes,
            size: 0,
        };
        scripted.send(&Message::Offer(offer)).await;
        let accepted = OfferAnswer {
            offer: OFFER,
            accepted: true,
        };
        while scripted.message().await != Message::OfferAnswer(accepted) {}
        let offered = OfferedDocument {
            offer: OFFER,
            document: document.creating_step(),
            access_key: document.access_key(),
        };
        scripted.send(&Message::OfferedDocument(offered)).await;
        while !matches!(scripted.message().await, Message::Tags(_)) {}
        scripted
    }

    /// Says a hello for `document`.
    pub(crate) async fn say_hello(&mut self, document: DocumentId) {
        let hello = Hello {
            document: self.naming.ours(document),
            program_run: [9; 8],
            step_formats: vec![claudia_core::storage::STEP_FORMAT],
        };
        self.send(&Message::Hello(hello)).await;
    }

    /// Whether the device's next message is a hello for `document`, and neither one for another nor that of a place connection.
    pub(crate) async fn hears_hello_for(&mut self, document: DocumentId) -> bool {
        match self.message().await {
            Message::Hello(hello) => hello.document == self.naming.theirs(document),
            Message::DeviceHello(_) => false,
            other => panic!("a hello first, not {other:?}"),
        }
    }

    /// Reads which people records and key slots the device has, which it says before its first have (D3203).
    pub(crate) async fn people_have(&mut self) -> PeopleHave {
        match self.message().await {
            Message::PeopleHave(have) => have,
            other => panic!("the people records it has, not {other:?}"),
        }
    }

    /// Sends `message`; before steps, the records of the openings that begin with them (D3274).
    pub(crate) async fn send(&mut self, message: &Message) {
        if let Message::Steps(steps) = message {
            let records = crate::sealed_document::records_before(steps);
            if !records.is_empty() {
                assert!(self.writes(&encode(&Message::Openings(records))).await);
            }
        }
        assert!(self.writes(&encode(message)).await);
    }

    /// The next message other than a ping and the records of openings, which go before steps. It pings while it waits, as every end does (D3164): a device busy with what came
    /// would else close the connection as quiet.
    pub(crate) async fn message(&mut self) -> Message {
        loop {
            match self.frames.frame().unwrap() {
                // The device's own pings, each just within a second, would keep the wait below from ever ending.
                Some(Received::Message(Message::Ping)) => {
                    self.pings().await;
                }
                Some(Received::Message(Message::Openings(_))) => {}
                Some(Received::Message(message)) => return message,
                Some(other) => panic!("not a message: {other:?}"),
                None => {
                    let more = read_more(&mut self.stream, &mut self.frames);
                    if timeout(PING_AFTER, more).await.is_err() {
                        // Fails when the device has closed, which the next read tells.
                        self.pings().await;
                    }
                }
            }
        }
    }
}

/// Reads what came on `stream` into `frames`.
async fn read_more(stream: &mut Box<dyn Bytes>, frames: &mut FrameReader) {
    let mut bytes = [0; 4096];
    let count = stream.read(&mut bytes).await.unwrap();
    assert_ne!(count, 0, "the device closed the connection");
    frames.push(&bytes[..count]);
}

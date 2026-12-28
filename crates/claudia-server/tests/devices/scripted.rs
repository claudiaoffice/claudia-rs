//! The other end of a connection to a device, scripted over a real socket: it says what it has and reads what comes. Every
//! test that plays a device goes through it, so that how two devices meet changes in one place (E18.14).

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::net::SocketAddr;
use std::sync::Arc;

use claudia_server::connection::PING_AFTER;
use claudia_server::connection::wire::{
    ConnectionEnd, DeviceHello, DeviceId, DocumentNaming, FrameReader, Hello, Message, Offer, OfferAnswer, OfferId,
    OfferedApp, OfferedDocument, Received, encode, preamble,
};
use claudia_server::host::PeopleHave;
use claudia_server::places::Places;
use claudia_server::program::DocumentId;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::task::JoinSet;
use tokio::time::timeout;

/// The id a scripted device says.
const SCRIPTED: DeviceId = DeviceId([5; 32]);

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

/// The random bytes a scripted end sends.
const RANDOM: [u8; 32] = [7; 32];

/// The other end of a connection, scripted over a real socket: it says what it has and reads what comes.
pub(crate) struct Scripted {
    pub(crate) stream: TcpStream,
    frames: FrameReader,
    /// How it names documents on this connection.
    pub(crate) naming: DocumentNaming,
}

impl Scripted {
    /// The end `end` of the connection on `stream`, the preambles exchanged.
    pub(crate) async fn meet(mut stream: TcpStream, end: ConnectionEnd) -> Self {
        stream.write_all(&preamble(&RANDOM)).await.unwrap();
        let mut frames = FrameReader::default();
        let theirs = loop {
            if let Some(theirs) = frames.preamble().unwrap() {
                break theirs;
            }
            read_more(&mut stream, &mut frames).await;
        };
        Self {
            stream,
            frames,
            naming: DocumentNaming::new(end, &RANDOM, &theirs),
        }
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
            device: SCRIPTED,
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
            device: SCRIPTED,
            document: self.naming.ours(document),
            program_run: [9; 8],
            step_formats: vec![1],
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

    pub(crate) async fn send(&mut self, message: &Message) {
        self.stream.write_all(&encode(message)).await.unwrap();
    }

    /// The next message other than a ping. It pings while it waits, as every end does (D3164): a device busy with what came
    /// would else close the connection as quiet.
    pub(crate) async fn message(&mut self) -> Message {
        loop {
            match self.frames.frame().unwrap() {
                Some(Received::Message(Message::Ping)) => {}
                Some(Received::Message(message)) => return message,
                Some(other) => panic!("not a message: {other:?}"),
                None => {
                    let more = read_more(&mut self.stream, &mut self.frames);
                    if timeout(PING_AFTER, more).await.is_err() {
                        // Fails when the device has closed, which the next read tells.
                        let _ = self.stream.write_all(&encode(&Message::Ping)).await;
                    }
                }
            }
        }
    }
}

/// Reads what came on `stream` into `frames`.
async fn read_more(stream: &mut TcpStream, frames: &mut FrameReader) {
    let mut bytes = [0; 4096];
    let count = stream.read(&mut bytes).await.unwrap();
    assert_ne!(count, 0, "the device closed the connection");
    frames.push(&bytes[..count]);
}

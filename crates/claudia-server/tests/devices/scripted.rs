//! The other end of a connection to a device, scripted over a real socket: it says what it has and reads what comes. Every
//! test that plays a device goes through it, so that how two devices meet changes in one place (E18.14).

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::net::SocketAddr;

use claudia_server::connection::wire::{
    ConnectionEnd, DeviceId, DocumentNaming, FrameReader, Hello, Message, Received, encode, preamble,
};
use claudia_server::host::PeopleHave;
use claudia_server::program::DocumentId;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// The random bytes a scripted end sends.
const RANDOM: [u8; 32] = [7; 32];

/// The other end of a connection, scripted over a real socket: it says what it has and reads what comes.
pub(crate) struct Scripted {
    pub(crate) stream: TcpStream,
    frames: FrameReader,
    /// How it names documents on this connection.
    naming: DocumentNaming,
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

    /// Dials the device at `address` and says a hello for `document`.
    pub(crate) async fn dial(address: SocketAddr, document: DocumentId) -> Self {
        let stream = TcpStream::connect(address).await.unwrap();
        let mut scripted = Self::meet(stream, ConnectionEnd::Dialler).await;
        scripted.say_hello(document).await;
        scripted
    }

    /// Says a hello for `document`.
    pub(crate) async fn say_hello(&mut self, document: DocumentId) {
        let hello = Hello {
            device: DeviceId([5; 32]),
            document: self.naming.ours(document),
            program_run: [9; 8],
            step_formats: vec![1],
        };
        self.send(&Message::Hello(hello)).await;
    }

    /// Whether the device's next message is a hello for `document`.
    pub(crate) async fn hears_hello_for(&mut self, document: DocumentId) -> bool {
        match self.message().await {
            Message::Hello(hello) => hello.document == self.naming.theirs(document),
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

    /// The next message other than a ping.
    pub(crate) async fn message(&mut self) -> Message {
        loop {
            match self.frames.frame().unwrap() {
                Some(Received::Message(Message::Ping)) => {}
                Some(Received::Message(message)) => return message,
                Some(other) => panic!("not a message: {other:?}"),
                None => read_more(&mut self.stream, &mut self.frames).await,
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

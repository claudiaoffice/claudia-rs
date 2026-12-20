//! The other end of a connection to a device, scripted over a real socket: it says what it has and reads what comes.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use claudia_server::connection::wire::{FrameReader, Hello, Message, PREAMBLE, Received, encode};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::{Device, creating_step};

/// The other end of a connection, scripted over a real socket: it says what it has and reads what comes.
pub(crate) struct Scripted {
    pub(crate) stream: TcpStream,
    frames: FrameReader,
}

impl Scripted {
    pub(crate) async fn dial(device: &Device) -> Self {
        let mut stream = TcpStream::connect(device.address()).await.unwrap();
        stream.write_all(&PREAMBLE).await.unwrap();
        let hello = Hello {
            document: creating_step().id,
            program_run: [9; 8],
            step_formats: vec![1],
        };
        stream.write_all(&encode(&Message::Hello(hello))).await.unwrap();
        let mut scripted = Self {
            stream,
            frames: FrameReader::default(),
        };
        while scripted.frames.preamble().unwrap().is_none() {
            scripted.fill().await;
        }
        scripted
    }

    pub(crate) async fn fill(&mut self) {
        let mut bytes = [0; 4096];
        let count = self.stream.read(&mut bytes).await.unwrap();
        assert_ne!(count, 0, "the device closed the connection");
        self.frames.push(&bytes[..count]);
    }

    /// The next message other than a ping.
    pub(crate) async fn message(&mut self) -> Message {
        loop {
            match self.frames.frame().unwrap() {
                Some(Received::Message(Message::Ping)) => {}
                Some(Received::Message(message)) => return message,
                Some(other) => panic!("not a message: {other:?}"),
                None => self.fill().await,
            }
        }
    }
}

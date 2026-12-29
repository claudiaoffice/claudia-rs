//! A window over a real `WebSocket`, for the tests of the window module (Taiga #1042): a program on a free port with a
//! data folder holding one document, and a client that speaks protocol 4's frames to it.

use std::path::Path;
use std::sync::LazyLock;
use std::time::Duration;

use clap::Parser;
use claudia_core::replication::{AllowAll, Dot, Key, PARAGRAPH_BREAK, Primitive, Primitives};
use claudia_server::program::{CommandLine, Program};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use crate::sealed_document::NewDocument;
pub(crate) use signing_in::hello_of;

#[path = "../signing_in/mod.rs"]
mod signing_in;

/// The document "letter", which [`seed`] makes: its id, another in every run (D3110).
pub(crate) static LETTER: Letter = Letter(LazyLock::new(|| {
    let letter = NewDocument::draw();
    (letter.id.to_string(), letter)
}));

/// See [`LETTER`].
pub(crate) struct Letter(LazyLock<(String, NewDocument)>);

impl std::ops::Deref for Letter {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0.0
    }
}

impl std::fmt::Display for Letter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self)
    }
}

impl Letter {
    /// The opening that made it, as protocol 4 writes one.
    pub(crate) fn opening(&self) -> &str {
        self.split_once('-').unwrap().0
    }
}

/// Each test file that shares this uses a part of it.
const _: fn(&Letter) -> &str = Letter::opening;

/// How long a test waits for a frame before it fails. A window that creates or opens a document pays for its password as a
/// person's does, which takes a busy computer many seconds.
const PATIENCE: Duration = Duration::from_secs(40);

/// Puts "letter", which reads "Hi", into the data folder `data`, with sessions idle for an hour;
/// returns the dot of its "i".
pub(crate) fn seed(data: &Path) -> Dot {
    let h = seed_text(data, "Hi", 5);
    Dot {
        counter: h.counter + 1,
        ..h
    }
}

/// Puts "letter", which reads `text`, into the data folder `data`, with sessions idle for an hour
/// and a lock of `radius` words; returns the dot of its first character, the next ones counting on from it.
pub(crate) fn seed_text(data: &Path, text: &str, radius: u32) -> Dot {
    let insert = |after, text: &str| {
        Primitives(vec![Primitive::Insert {
            sequence: Key::of_document("body"),
            after,
            text: text.to_owned(),
        }])
    };
    let letter = &LETTER.0.1;
    let mut replica = letter.make(data, insert(None, &PARAGRAPH_BREAK.to_string()));
    let (author, created) = (letter.author(), letter.id.creating_step());
    let typed = replica
        .make(author, 0, insert(Some(created), text), &AllowAll)
        .unwrap()
        .id;
    drop(replica);
    // The program runs on the wall clock: an hour of idle time keeps it from ending a session in a test.
    std::fs::write(
        data.join("settings.toml"),
        format!("format = 1\n[locks]\nidle = 3600\nlongest = 3600\nradius = {radius}\n"),
    )
    .unwrap();
    typed
}

/// A program serving the data folder `data` on a free port until the sender is dropped, and its address.
pub(crate) async fn serve(data: &Path) -> (String, oneshot::Sender<()>) {
    let arguments = ["claudia".into(), "--data".into(), data.as_os_str().to_owned()];
    let program = Program::start(CommandLine::parse_from(arguments)).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let (stop, stopped) = oneshot::channel::<()>();
    tokio::spawn(program.serve(listener, async {
        let _ = stopped.await;
    }));
    (address, stop)
}

/// As [`serve`], once a program that is stopping has let go of the data folder `data`.
pub(crate) async fn serve_once_free(data: &Path) -> (String, oneshot::Sender<()>) {
    let free = async {
        while claudia_server::program::DataFolder::lock(data).is_err() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(PATIENCE, free)
        .await
        .expect("the program stops in time");
    serve(data).await
}

/// A window's `WebSocket` to a document.
pub(crate) struct Client {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

/// What came on a window's `WebSocket`.
#[derive(Debug, PartialEq)]
pub(crate) enum Came {
    /// A text frame, read as JSON.
    Frame(Value),
    /// The close, with its code and reason.
    Closed(u16, String),
}

impl Client {
    /// Opens the `WebSocket` of the document `id` at `address`.
    pub(crate) async fn open(address: &str, id: &str) -> Self {
        let url = format!("ws://{address}/api/docs/{id}/ws");
        let (socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
        Self { socket }
    }

    /// Sends `frame` as it is.
    pub(crate) async fn send_text(&mut self, frame: &str) {
        self.socket.send(Message::text(frame)).await.unwrap();
    }

    /// Sends the request `id` of `method` with `params`.
    pub(crate) async fn request(&mut self, id: i64, method: &str, params: Value) {
        let frame = json!({"id": id, "method": method, "params": params});
        self.send_text(&frame.to_string()).await;
    }

    /// Sends protocol 4's hello for Ana, with `more` in its parameters.
    pub(crate) async fn hello(&mut self, more: Value) {
        self.request(1, "hello", hello_of("Ana", &more)).await;
    }

    /// Opens the document `id` at `address` and says hello: returns the window and the welcome's result.
    pub(crate) async fn welcomed(address: &str, id: &str) -> (Self, Value) {
        let mut client = Self::open(address, id).await;
        client.hello(json!({})).await;
        let answer = client.frame().await;
        assert_eq!(answer["ok"], json!(true), "{answer}");
        (client, answer["result"].clone())
    }

    /// Sends a binary frame, which protocol 4 never sends.
    pub(crate) async fn send_binary(&mut self) {
        self.socket.send(Message::binary(vec![1, 2])).await.unwrap();
    }

    /// Sends a `WebSocket` ping.
    pub(crate) async fn ping(&mut self) {
        self.socket.send(Message::Ping(Vec::new().into())).await.unwrap();
    }

    /// Closes the `WebSocket` with 1000, as a window that goes.
    pub(crate) async fn close(&mut self) {
        self.socket.close(None).await.unwrap();
    }

    /// What comes next: a frame, or the close.
    pub(crate) async fn next(&mut self) -> Came {
        loop {
            let message = tokio::time::timeout(PATIENCE, self.socket.next())
                .await
                .expect("something comes in time");
            match message {
                Some(Ok(Message::Text(text))) => return Came::Frame(serde_json::from_str(&text).unwrap()),
                Some(Ok(Message::Close(frame))) => {
                    let (code, reason) = frame.map_or((1005, String::new()), |CloseFrame { code, reason }| {
                        (code.into(), reason.to_string())
                    });
                    // Reading on answers the close, as a browser does, until claudia lets go of the socket.
                    let answered = async { while let Some(Ok(_)) = self.socket.next().await {} };
                    tokio::time::timeout(PATIENCE, answered)
                        .await
                        .expect("claudia lets go once answered");
                    return Came::Closed(code, reason);
                }
                Some(Ok(_)) => {}
                Some(Err(error)) => panic!("the socket failed: {error}"),
                None => return Came::Closed(1006, String::new()),
            }
        }
    }

    /// The next frame, which must come before the close.
    pub(crate) async fn frame(&mut self) -> Value {
        match self.next().await {
            Came::Frame(frame) => frame,
            Came::Closed(code, reason) => panic!("closed with {code} ({reason}) before a frame"),
        }
    }

    /// The close code, after any frames, which are returned.
    pub(crate) async fn closed(&mut self) -> (u16, Vec<Value>) {
        let mut frames = Vec::new();
        loop {
            match self.next().await {
                Came::Frame(frame) => frames.push(frame),
                Came::Closed(code, _) => return (code, frames),
            }
        }
    }
}

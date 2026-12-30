//! Windows over a real `WebSocket`, served here rather than by the program (Taiga #1042), where a test needs what the
//! program does not let it set: a store that fails or panics, a short hello wait, small socket buffers, another
//! device's steps. Each window is told why it closes (D3104).

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::Path;
use axum::extract::ws::WebSocketUpgrade;
use axum::routing::get;
use claudia_core::replication::{AllowAll, Dot, Key, OpeningId, Primitive, Primitives, Replica};
use claudia_core::storage::{SealedStep, Store};
use claudia_document_file::JsonLinesStore;
use claudia_encrypt::PasswordCost;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::{TcpSocket, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;

use super::Windows;
use crate::documents::{Documents, OpenStore};
use crate::host::{RequestToken, TextEdit, WindowCharId, WindowEvent};
use crate::new_document::new_document;
use crate::program::{DataFolder, DocumentId};
use crate::signed_in;

#[path = "../../tests/failing_store/mod.rs"]
mod failing_store;

use failing_store::{FailingStore, Then};

/// How long a test waits for a frame.
const PATIENCE: Duration = Duration::from_secs(10);

/// The document "letter", named by the creating step another device makes in these tests, its opening 77 (D3110).
const LETTER: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x4d),
    counter: 1,
});

/// A socket buffer small enough that a window that reads nothing fills it at once.
const SMALL_BUFFER: u32 = 4096;

/// A socket of a window.
pub(super) type Socket = WebSocketStream<TcpStream>;

/// A folder of its own for one test, deleted when the test ends.
pub(super) struct Scratch(std::path::PathBuf);

impl Scratch {
    pub(super) fn new(test: &str) -> Self {
        let path = std::env::temp_dir()
            .join("claudia-server-tests")
            .join(format!("{}-unit-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    /// The data folder, locked.
    pub(super) fn data(&self) -> DataFolder {
        DataFolder::lock(&self.0).unwrap_or_else(|error| panic!("{error}"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Windows served on a free port until `stop` is set: the address, the documents, the stop, and the server, which
/// ends at the stop, with its connections, but not the windows' tasks: `axum` does not wait for an upgraded socket.
pub(super) struct Served<S> {
    pub(super) address: String,
    pub(super) documents: Arc<Documents<S>>,
    pub(super) stop: watch::Sender<bool>,
    server: JoinHandle<()>,
}

/// Serves the windows of `documents`, made by `windows` from them, with small socket buffers if `small`.
pub(super) fn serve<S: Store + Send + 'static>(
    documents: Documents<S>,
    small: bool,
    windows: impl FnOnce(Windows<S>) -> Windows<S>,
) -> Served<S>
where
    S::Error: Send + Sync + 'static,
{
    let documents = Arc::new(documents.with_password_cost(PasswordCost::cheap()));
    let (stop, stopped) = watch::channel(false);
    let windows = windows(Windows::new(Arc::clone(&documents), stopped.clone()));
    let router = Router::new().route(
        "/api/docs/{id}/ws",
        get(move |upgrade: WebSocketUpgrade, Path(id): Path<String>| {
            let windows = windows.clone();
            async move { windows.open(upgrade, id) }
        }),
    );
    let socket = TcpSocket::new_v4().unwrap_or_else(|error| panic!("{error}"));
    if small {
        // The sockets accepted take the listener's buffer sizes.
        socket
            .set_send_buffer_size(SMALL_BUFFER)
            .unwrap_or_else(|error| panic!("{error}"));
    }
    let any_port = "127.0.0.1:0".parse().unwrap_or_else(|error| panic!("{error}"));
    socket.bind(any_port).unwrap_or_else(|error| panic!("{error}"));
    let listener = socket.listen(16).unwrap_or_else(|error| panic!("{error}"));
    let address = listener.local_addr().map_or_default(|address| address.to_string());
    let mut stopping = stopped;
    let server = tokio::spawn(async move {
        let shutdown = async move {
            let _ = stopping.wait_for(|stopping| *stopping).await;
        };
        let _ = axum::serve(listener, router).with_graceful_shutdown(shutdown).await;
    });
    Served {
        address,
        documents,
        stop,
        server,
    }
}

/// Opens the socket of document `id` at `address`, with a small buffer if `small`.
async fn open(address: &str, id: &str, small: bool) -> Socket {
    let socket = TcpSocket::new_v4().unwrap_or_else(|error| panic!("{error}"));
    if small {
        socket
            .set_recv_buffer_size(SMALL_BUFFER)
            .unwrap_or_else(|error| panic!("{error}"));
    }
    let server = address.parse().unwrap_or_else(|error| panic!("{error}"));
    let stream = socket.connect(server).await.unwrap_or_else(|error| panic!("{error}"));
    let url = format!("ws://{address}/api/docs/{id}/ws");
    let (socket, _) = tokio_tungstenite::client_async(url, stream)
        .await
        .unwrap_or_else(|error| panic!("{error}"));
    socket
}

/// Opens the socket of document `id` and says hello with `more` in it.
pub(super) async fn hello(address: &str, id: &str, more: Value) -> Socket {
    let mut socket = open(address, id, false).await;
    say_hello(&mut socket, more).await;
    socket
}

/// Says protocol 4's hello on `socket`, with `more` in it.
async fn say_hello(socket: &mut Socket, more: Value) {
    let params = crate::signing_in::hello_of("Ana", &more);
    send(socket, json!({"id": 1, "method": "hello", "params": params})).await;
}

pub(super) async fn send(socket: &mut Socket, frame: Value) {
    socket
        .send(Message::text(frame.to_string()))
        .await
        .unwrap_or_else(|error| panic!("{error}"));
}

/// The frames that come, up to the close, and its code.
pub(super) async fn until_closed(socket: &mut Socket) -> (Vec<Value>, u16) {
    let mut frames = Vec::new();
    loop {
        let message = tokio::time::timeout(PATIENCE, socket.next())
            .await
            .unwrap_or_else(|_| panic!("closed in time, after {} frames", frames.len()));
        match message {
            Some(Ok(Message::Text(text))) => frames.push(serde_json::from_str(&text).unwrap_or_default()),
            Some(Ok(Message::Close(frame))) => return (frames, frame.map_or(1005, |frame| frame.code.into())),
            Some(Ok(_)) => {}
            Some(Err(_)) | None => return (frames, 1006),
        }
    }
}

/// The next text frame.
pub(super) async fn frame(socket: &mut Socket) -> Value {
    loop {
        match tokio::time::timeout(PATIENCE, socket.next()).await {
            Ok(Some(Ok(Message::Text(text)))) => return serde_json::from_str(&text).unwrap_or_default(),
            Ok(Some(Ok(Message::Ping(_) | Message::Pong(_)))) => {}
            other => panic!("no frame: {other:?}"),
        }
    }
}

/// A new document's id and its first paragraph break's id, as the welcome of `socket` and `paragraphs` say.
pub(super) async fn created(socket: &mut Socket) -> (String, Value) {
    let welcome = frame(socket).await;
    let doc = welcome["result"]["doc"].as_str().unwrap_or_default().to_owned();
    send(socket, json!({"id": 2, "method": "paragraphs", "params": {}})).await;
    let paragraphs = frame(socket).await;
    (doc, paragraphs["result"]["paragraphs"][0]["id"].clone())
}

/// Another device's steps on "letter": its creating step, then `more` steps, each putting `size` letters at the head.
fn steps_of_a_peer(more: usize, size: usize) -> Vec<SealedStep> {
    let mut peer = Replica::new(OpeningId::from_random(77));
    let typing = |text: String| {
        Primitives(vec![Primitive::Insert {
            sequence: Key::of_document("body"),
            after: None,
            text,
        }])
    };
    let created = peer.create(
        signed_in::founding_author(LETTER),
        0,
        typing("\u{2029}".to_owned()),
        &AllowAll,
    );
    let mut steps = vec![created.unwrap_or_else(|error| panic!("{error:?}")).clone()];
    for _ in 0..more {
        let step = peer.make(
            signed_in::founding_author(LETTER),
            0,
            typing("x".repeat(size)),
            &AllowAll,
        );
        steps.push(step.unwrap_or_else(|error| panic!("{error:?}")).clone());
    }
    steps.iter().map(SealedStep::seal).collect()
}

/// Windows on "letter", kept in the data folder of `scratch`, made by another device, whose steps of `steps_of_a_peer`
/// after the creating step can be taken in.
async fn letter(scratch: &Scratch, small: bool) -> Served<JsonLinesStore> {
    let mut store =
        crate::claudia_file::open(&scratch.0, &LETTER.to_string()).unwrap_or_else(|error| panic!("{error}"));
    signed_in::add_people(&mut store, LETTER);
    let stored = store.append(steps_of_a_peer(0, 0).remove(0));
    stored.unwrap_or_else(|error| panic!("{error}"));
    drop(store);
    let served = serve(Documents::new(scratch.data()), small, |windows| windows);
    // Attaching starts the document host.
    drop(signed_in::window(&served.documents, LETTER).await);
    served
}

#[tokio::test]
async fn a_window_whose_store_fails_is_refused_its_edit_and_closed_with_4513() {
    let scratch = Scratch::new("window-store-fails");
    let documents = Documents::with_stores(scratch.data(), |_| {
        let mut store = FailingStore::default();
        store.saves_from = Some(0);
        Ok(store)
    });
    let served = serve(documents, false, |windows| windows);
    let mut window = hello(&served.address, "new", json!({"create": true})).await;
    let (_, paragraph) = created(&mut window).await;
    send(
        &mut window,
        json!({"id": 3, "method": "replace_text", "params": {"after": paragraph, "text": "a"}}),
    )
    .await;
    let (frames, code) = until_closed(&mut window).await;
    let answer = frames.iter().find(|frame| frame["id"] == json!(3));
    assert_eq!(
        answer.map(|answer| answer["error"]["code"].clone()),
        Some(json!("not_saved")),
        "{frames:?}"
    );
    assert_eq!(code, 4513);
}

/// A store that keeps the three people records of who creates the document, and does `then` at the next.
fn keeps_no_invitation(then: Then) -> FailingStore {
    let mut store = FailingStore::default();
    store.people_from = Some((3, then));
    store
}

/// The code is told only once the invitation is kept: neither a store that fails nor a document host that ends leaves one.
#[tokio::test]
async fn an_invitation_that_is_not_kept_is_refused() {
    let fails: OpenStore<FailingStore> = |_| Ok(keeps_no_invitation(Then::Fail));
    let panics: OpenStore<FailingStore> = |_| Ok(keeps_no_invitation(Then::Panic));
    for (open_store, why, closed) in [(fails, "not_saved", 4513), (panics, "restarted", 4512)] {
        let scratch = Scratch::new(&format!("window-invitation-{why}"));
        let served = serve(Documents::with_stores(scratch.data(), open_store), false, |windows| {
            windows
        });
        let mut window = hello(&served.address, "new", json!({"create": true})).await;
        created(&mut window).await;
        let ben = json!({"user": "Ben", "role": "editor"});
        send(&mut window, json!({"id": 3, "method": "add_user", "params": ben})).await;
        let (frames, code) = until_closed(&mut window).await;
        let answer = frames.iter().find(|frame| frame["id"] == json!(3));
        assert_eq!(
            answer.map(|answer| answer["error"]["code"].clone()),
            Some(json!(why)),
            "{frames:?}"
        );
        assert_eq!(code, closed);
    }
}

#[tokio::test]
async fn a_window_whose_document_host_panics_is_closed_with_4512() {
    let scratch = Scratch::new("window-host-panics");
    // The creating step is the first append, the result of the first session the second.
    let documents = Documents::with_stores(scratch.data(), |_| Ok(FailingStore::after(1, Then::Panic)));
    let served = serve(documents, false, |windows| windows);
    let mut typing = hello(&served.address, "new", json!({"create": true})).await;
    let (doc, paragraph) = created(&mut typing).await;
    let mut watching = hello(&served.address, &doc, json!({})).await;
    frame(&mut watching).await;
    send(
        &mut typing,
        json!({"id": 3, "method": "replace_text", "params": {"after": paragraph, "text": "a"}}),
    )
    .await;
    frame(&mut typing).await;
    frame(&mut typing).await;
    // The typing window goes: its session ends, and the document host panics as it stores the result.
    drop(typing);
    let (_, code) = until_closed(&mut watching).await;
    assert_eq!(code, 4512);
}

#[tokio::test]
async fn a_hello_whose_document_host_ends_as_it_opens_is_refused_with_4512() {
    let scratch = Scratch::new("window-host-ends-at-hello");
    let documents: Documents<FailingStore> = Documents::with_stores(scratch.data(), |_| {
        panic!("the store panics as it opens, as the test wants")
    });
    let served = serve(documents, false, |windows| windows);
    let mut window = hello(&served.address, "new", json!({"create": true})).await;
    let (frames, code) = until_closed(&mut window).await;
    assert_eq!(
        frames.first().map(|answer| answer["error"]["code"].clone()),
        Some(json!("restarted"))
    );
    assert_eq!(code, 4512);
}

#[tokio::test]
async fn paragraphs_asked_of_a_document_host_that_ends_meanwhile_are_refused() {
    let scratch = Scratch::new("window-paragraphs-closing");
    // `paragraphs` ends the live session first, whose result is the second append: the document host panics.
    let documents = Documents::with_stores(scratch.data(), |_| Ok(FailingStore::after(1, Then::Panic)));
    let served = serve(documents, false, |windows| windows);
    let mut window = hello(&served.address, "new", json!({"create": true})).await;
    let (_, paragraph) = created(&mut window).await;
    send(
        &mut window,
        json!({"id": 3, "method": "replace_text", "params": {"after": paragraph, "text": "a"}}),
    )
    .await;
    frame(&mut window).await;
    frame(&mut window).await;
    send(&mut window, json!({"id": 4, "method": "paragraphs", "params": {}})).await;
    let (frames, code) = until_closed(&mut window).await;
    let answer = frames.iter().find(|frame| frame["id"] == json!(4));
    assert_eq!(
        answer.map(|answer| answer["error"]["code"].clone()),
        Some(json!("restarted")),
        "{frames:?}"
    );
    assert_eq!(code, 4512);
}

/// The window pings every 50 ms for up to 2 s, ten times the wait, reading as it goes, and stops at the close, so that
/// it writes nothing after it: the close comes while it pings, as pings put off no deadline.
#[tokio::test]
async fn a_window_that_says_no_hello_in_time_is_closed_with_4408_whatever_it_pings() {
    let scratch = Scratch::new("window-late");
    let documents = Documents::with_stores(scratch.data(), |_| Ok(FailingStore::default()));
    let served = serve(documents, false, |windows| {
        windows.with_hello_wait(Duration::from_millis(200))
    });
    let mut window = open(&served.address, "new", false).await;
    let mut closed = None;
    for _ in 0..40 {
        window
            .send(Message::Ping(Vec::new().into()))
            .await
            .unwrap_or_else(|error| panic!("{error}"));
        let pause = tokio::time::sleep(Duration::from_millis(50));
        tokio::pin!(pause);
        loop {
            tokio::select! {
                () = &mut pause => break,
                message = window.next() => match message {
                    Some(Ok(Message::Close(frame))) => {
                        closed = Some(frame.map_or(1005, |frame| u16::from(frame.code)));
                        break;
                    }
                    Some(Ok(_)) => {}
                    other => panic!("the socket ended before its close: {other:?}"),
                },
            }
        }
        if closed.is_some() {
            break;
        }
    }
    assert_eq!(closed, Some(4408), "closed at the wait while the window pinged");
}

/// A window that reads nothing does not keep its task alive after the stop: the task gives up its send within its wait,
/// and its close within its own. Each window's task holds the documents: once it ends, only the test does.
#[tokio::test]
async fn a_window_that_reads_nothing_ends_its_task_after_the_stop() {
    let scratch = Scratch::new("window-stops-unread");
    let served = letter(&scratch, true).await;
    let mut slow = open(&served.address, &LETTER.to_string(), true).await;
    say_hello(&mut slow, json!({})).await;
    frame(&mut slow).await;
    let connection = served.documents.connection(LETTER);
    let connection = connection.unwrap_or_else(|| panic!("a document host runs"));
    for step in steps_of_a_peer(40, 1024).into_iter().skip(1) {
        assert!(connection.receive(step).await);
    }
    drop(connection);
    // The document host sends the window its events, and its task blocks on a socket nobody reads.
    tokio::time::sleep(Duration::from_millis(300)).await;
    served.stop.send_replace(true);
    let _ = served.server.await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while Arc::strong_count(&served.documents) > 1 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the window's task ended after the stop"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    drop(slow);
}

#[tokio::test]
async fn the_events_another_windows_edit_made_are_waiting_once_the_edit_is_answered() {
    let scratch = Scratch::new("window-event-now");
    let documents = Documents::with_stores(scratch.data(), |_| Ok(FailingStore::default()));
    let documents = documents.with_password_cost(PasswordCost::cheap());
    let typing = documents
        .create(new_document("Ana", ""))
        .await
        .unwrap_or_else(|error| panic!("{error}"));
    let id = typing.document();
    let mut other = signed_in::window(&documents, id)
        .await
        .unwrap_or_else(|error| panic!("{error}"));
    let text = typing.shown_text().await.unwrap_or_else(|| panic!("the text"));
    let first = text.paragraphs.first().map(|paragraph| paragraph.id);
    // Enter: a step of its own (D3121), which the other window is shown as soon as it is made.
    let edit = TextEdit {
        after: first.map(WindowCharId::Real),
        remove: None,
        text: "\u{2029}".to_owned(),
    };
    let done = typing.replace_text(RequestToken("1".to_owned()), edit).await;
    assert!(done.is_ok(), "{done:?}");
    assert!(
        matches!(other.event_now(), Some(WindowEvent::Text { cause: None, .. })),
        "the other window's text event is there by the answer"
    );
}

/// D3133: a window that says hello while another types in a lock session is welcomed, then sent the session's preview
/// as its first `previews`, after the others' places and held words, so that it draws what is typed from the start.
#[tokio::test]
async fn a_window_welcomed_while_another_types_is_sent_the_preview_right_after_its_welcome() {
    let scratch = Scratch::new("window-welcome-preview");
    let served = serve(Documents::new(scratch.data()), false, |windows| windows);
    let mut typing = hello(&served.address, "new", json!({"create": true})).await;
    let (doc, paragraph) = created(&mut typing).await;
    send(
        &mut typing,
        json!({"id": 3, "method": "replace_text", "params": {"after": paragraph, "text": "Hi"}}),
    )
    .await;
    while frame(&mut typing).await["id"] != json!(3) {}
    let mut late = hello(&served.address, &doc, json!({})).await;
    assert_eq!(frame(&mut late).await["id"], json!(1), "the welcome first");
    // Where the others are and the words they hold come first (D3107), then what is typed in them.
    let mut events = Vec::new();
    let previews = loop {
        let next = frame(&mut late).await;
        if next["event"] == json!("previews") {
            break next;
        }
        events.push(next["event"].clone());
    };
    assert_eq!(events.last(), Some(&json!("held")), "{events:?}");
    assert_eq!(
        (
            previews["data"]["items"][0]["text"].clone(),
            previews["data"]["items"][0]["caret"].clone(),
            previews["data"]["items"][0]["user"].clone(),
            previews["data"]["items"][0]["own_window"].clone(),
        ),
        (json!("Hi"), json!(2), json!("Ana"), json!(true))
    );
}

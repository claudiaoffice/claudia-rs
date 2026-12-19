//! Windows on documents whose stores fail or panic, over a real `WebSocket` (Taiga #1042): the window is told why it
//! closes (D3104). The program's own stores cannot be made to fail from outside, so these windows are served here,
//! on documents of the tests' failing store.

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::Path;
use axum::extract::ws::WebSocketUpgrade;
use axum::routing::get;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use super::Windows;
use crate::documents::Documents;
use crate::program::DataFolder;

#[path = "../../tests/failing_store/mod.rs"]
mod failing_store;

use failing_store::{FailingStore, Then};

/// How long a test waits for a frame.
const PATIENCE: Duration = Duration::from_secs(10);

/// A socket of a window.
type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// A folder of its own for one test, deleted when the test ends.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir()
            .join("claudia-server-tests")
            .join(format!("{}-unit-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Serves the windows of `documents` on a free port: its address, and the documents.
async fn serve(documents: Documents<FailingStore>) -> (String, Arc<Documents<FailingStore>>) {
    let documents = Arc::new(documents);
    let (stopping, stopped) = watch::channel(false);
    // Kept for as long as the test runs: a sender gone is a stop.
    std::mem::forget(stopping);
    let windows = Windows::new(Arc::clone(&documents), "Ana", stopped);
    let router = Router::new().route(
        "/api/docs/{id}/ws",
        get(move |upgrade: WebSocketUpgrade, Path(id): Path<String>| {
            let windows = windows.clone();
            async move { windows.open(upgrade, id) }
        }),
    );
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .unwrap_or_else(|error| panic!("{error}"));
    let address = listener.local_addr().map_or_default(|address| address.to_string());
    tokio::spawn(async move { axum::serve(listener, router).await });
    (address, documents)
}

/// Opens the socket of document `id` and says `hello` with `more` in it.
async fn hello(address: &str, id: &str, more: Value) -> Socket {
    let url = format!("ws://{address}/api/docs/{id}/ws");
    let (mut socket, _) = tokio_tungstenite::connect_async(url)
        .await
        .unwrap_or_else(|error| panic!("{error}"));
    let mut params = json!({"protocol": 4, "user": "Ana", "password": ""});
    if let (Some(params), Some(more)) = (params.as_object_mut(), more.as_object()) {
        params.extend(more.clone());
    }
    send(&mut socket, json!({"id": 1, "method": "hello", "params": params})).await;
    socket
}

async fn send(socket: &mut Socket, frame: Value) {
    socket
        .send(Message::text(frame.to_string()))
        .await
        .unwrap_or_else(|error| panic!("{error}"));
}

/// The frames that come, up to the close, and its code.
async fn until_closed(socket: &mut Socket) -> (Vec<Value>, u16) {
    let mut frames = Vec::new();
    loop {
        let message = tokio::time::timeout(PATIENCE, socket.next())
            .await
            .unwrap_or_else(|_| panic!("closed in time, after {frames:?}"));
        match message {
            Some(Ok(Message::Text(text))) => frames.push(serde_json::from_str(&text).unwrap_or_default()),
            Some(Ok(Message::Close(frame))) => return (frames, frame.map_or(1005, |frame| frame.code.into())),
            Some(Ok(_)) => {}
            Some(Err(_)) | None => return (frames, 1006),
        }
    }
}

/// The next text frame.
async fn frame(socket: &mut Socket) -> Value {
    loop {
        match tokio::time::timeout(PATIENCE, socket.next()).await {
            Ok(Some(Ok(Message::Text(text)))) => return serde_json::from_str(&text).unwrap_or_default(),
            Ok(Some(Ok(Message::Ping(_) | Message::Pong(_)))) => {}
            other => panic!("no frame: {other:?}"),
        }
    }
}

/// A new document's id and its first paragraph break's id, as the welcome of `socket` and `paragraphs` say.
async fn created(socket: &mut Socket) -> (String, Value) {
    let welcome = frame(socket).await;
    let doc = welcome["result"]["doc"].as_str().unwrap_or_default().to_owned();
    send(socket, json!({"id": 2, "method": "paragraphs", "params": {}})).await;
    let paragraphs = frame(socket).await;
    (doc, paragraphs["result"]["paragraphs"][0]["id"].clone())
}

#[tokio::test]
async fn a_window_whose_store_fails_is_refused_its_edit_and_closed_with_4513() {
    let scratch = Scratch::new("window-store-fails");
    let data = DataFolder::lock(&scratch.0).unwrap_or_else(|error| panic!("{error}"));
    let documents = Documents::with_stores(data, |_| {
        let mut store = FailingStore::default();
        store.saves_from = Some(0);
        Ok(store)
    });
    let (address, _documents) = serve(documents).await;
    let mut window = hello(&address, "new", json!({"create": true})).await;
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

#[tokio::test]
async fn a_window_whose_document_host_panics_is_closed_with_4512() {
    let scratch = Scratch::new("window-host-panics");
    let data = DataFolder::lock(&scratch.0).unwrap_or_else(|error| panic!("{error}"));
    // The creating step is the first append, the result of the first session the second.
    let documents = Documents::with_stores(data, |_| Ok(FailingStore::after(1, Then::Panic)));
    let (address, _documents) = serve(documents).await;
    let mut typing = hello(&address, "new", json!({"create": true})).await;
    let (doc, paragraph) = created(&mut typing).await;
    let mut watching = hello(&address, &doc, json!({})).await;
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
async fn paragraphs_asked_of_a_document_host_that_ends_meanwhile_are_refused() {
    let scratch = Scratch::new("window-paragraphs-closing");
    let data = DataFolder::lock(&scratch.0).unwrap_or_else(|error| panic!("{error}"));
    // `paragraphs` ends the live session first, whose result is the second append: the document host panics.
    let documents = Documents::with_stores(data, |_| Ok(FailingStore::after(1, Then::Panic)));
    let (address, _documents) = serve(documents).await;
    let mut window = hello(&address, "new", json!({"create": true})).await;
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

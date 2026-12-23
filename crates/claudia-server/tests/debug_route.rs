//! The debug route (Taiga #1049, D3100): with `--debug`, each open document's fingerprint for the end-to-end tests;
//! without it, nothing under `/debug/`.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod common;
mod empty_document;

use std::path::Path;

use clap::Parser;
use claudia_core::replication::{AllowAll, AuthorId, Dot, Key, OpeningId, Primitive, Primitives, Replica};
use claudia_core::storage::SealedStep;
use claudia_server::documents::Documents;
use claudia_server::program::{CommandLine, DataFolder, DocumentId, Program};
use common::Scratch;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

/// The document "letter": named by the creating step another device makes in these tests, its opening 77 (D3110).
const LETTER: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x4d),
    counter: 1,
});

/// Puts the document `id` into the data folder `data`, holding a step of another device's that types `text`.
async fn seed(data: &Path, id: DocumentId, text: &str) {
    empty_document::make(data, id);
    let documents = Documents::new(DataFolder::lock(data).unwrap());
    let window = documents.attach_window(id).await.unwrap();
    let mut peer = Replica::new(OpeningId::from_random(77));
    let typing = Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: text.to_owned(),
    }]);
    let step = SealedStep::seal(peer.create(AuthorId(7), 0, typing, &AllowAll).unwrap());
    assert!(documents.connection(id).unwrap().receive(step).await);
    // A text with no paragraph break shows nothing to a window (D3073), so no event says the step is in: the
    // fingerprint does, once the document host has taken it in.
    while documents.debug_fingerprint(id).await.unwrap().heads.is_empty() {
        tokio::task::yield_now().await;
    }
    drop(window);
    documents.stop().await;
}

/// A program on a free port with the data folder `data` and the options `options`, serving until the sender is
/// dropped.
async fn serve(data: &Path, options: &[&str]) -> (String, oneshot::Sender<()>) {
    let mut arguments = vec!["claudia".into(), "--data".into(), data.as_os_str().to_owned()];
    arguments.extend(options.iter().map(Into::into));
    let program = Program::start(CommandLine::parse_from(arguments)).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let (stop, stopped) = oneshot::channel::<()>();
    tokio::spawn(program.serve(listener, async {
        let _ = stopped.await;
    }));
    (address, stop)
}

/// The status line, the headers and the body of a GET of `path`.
async fn get(address: &str, path: &str) -> (String, String, String) {
    request(address, "GET", path).await
}

/// The status line, the headers and the body of a request with `method`, without a body, of `path`.
async fn request(address: &str, method: &str, path: &str) -> (String, String, String) {
    let mut stream = TcpStream::connect(address).await.unwrap();
    let request =
        format!("{method} {path} HTTP/1.1\r\nHost: {address}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    let (head, body) = response.split_once("\r\n\r\n").unwrap();
    let (status, headers) = head.split_once("\r\n").unwrap();
    (status.to_owned(), headers.to_lowercase(), body.to_owned())
}

#[tokio::test]
async fn with_debug_an_open_documents_fingerprint_is_answered_in_json() {
    let scratch = Scratch::new("debug-fingerprint");
    seed(scratch.path(), LETTER, "hello").await;
    let (address, _stop) = serve(scratch.path(), &["--debug"]).await;
    let (status, headers, body) = get(&address, &format!("/debug/documents/{LETTER}/fingerprint")).await;
    assert_eq!(status, "HTTP/1.1 200 OK");
    assert!(headers.contains("content-type: application/json"), "{headers}");
    let answer: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(answer["document"], LETTER.to_string());
    assert_eq!(answer["main"]["version"], 1);
    assert_eq!(answer["main"]["texts"][0]["text"], "hello");
    assert_eq!(answer["main"]["heads"].as_array().unwrap().len(), 1);
    assert_eq!(answer["author_place"], serde_json::Value::Null);
    let capitals = LETTER.to_string().to_uppercase();
    let path = format!("/debug/documents/{capitals}/fingerprint");
    assert_eq!(get(&address, &path).await.0, "HTTP/1.1 404 Not Found", "D3114");
}

#[tokio::test]
async fn with_debug_a_document_that_is_not_open_has_no_fingerprint() {
    let scratch = Scratch::new("debug-missing");
    let (address, _stop) = serve(scratch.path(), &["--debug"]).await;
    for path in [
        &format!("/debug/documents/{LETTER}/fingerprint"),
        "/debug/documents/..%2Fetc/fingerprint",
        "/debug/elsewhere",
    ] {
        assert_eq!(get(&address, path).await.0, "HTTP/1.1 404 Not Found", "{path}");
    }
    assert!(!scratch.path().join("documents").join(LETTER.to_string()).exists());
}

/// Must not break: E18.2. The key risk of the debug route: it answers with a document's content, so a program a
/// person started without `--debug` must not serve it, nor anything else under `/debug/`.
#[tokio::test]
async fn must_not_break_without_debug_nothing_is_served_under_debug() {
    let scratch = Scratch::new("debug-off");
    seed(&scratch.path().join("data"), LETTER, "hello").await;
    let web = scratch.path().join("web");
    std::fs::create_dir_all(&web).unwrap();
    std::fs::write(web.join("index.html"), "<p>claudia</p>").unwrap();
    let web = web.to_str().unwrap().to_owned();
    let (address, _stop) = serve(&scratch.path().join("data"), &["--web", &web]).await;
    for path in [&format!("/debug/documents/{LETTER}/fingerprint"), "/debug", "/debug/"] {
        for method in ["GET", "POST", "DELETE"] {
            let status = request(&address, method, path).await.0;
            assert_eq!(status, "HTTP/1.1 404 Not Found", "{method} {path}");
        }
    }
    assert_eq!(get(&address, "/admin").await.2, "<p>claudia</p>");
}

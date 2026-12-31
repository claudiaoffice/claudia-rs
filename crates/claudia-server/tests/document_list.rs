//! The list of the device's documents, `GET /api/docs`, which the front page asks for (E18.2, D3099).

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod claudia_file;
mod common;
mod sealed_document;
mod signed_in;
#[expect(dead_code, reason = "the tests of the list type nothing")]
mod window_client;

use common::Scratch;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use window_client::{Client, LETTER, seed, serve};

/// The answer to `GET /api/docs` at `address` with the header lines `headers`: the status line, the headers and the
/// body.
async fn asked(address: &str, headers: &str) -> (String, String, String) {
    let mut stream = TcpStream::connect(address).await.unwrap();
    let request = format!("GET /api/docs HTTP/1.1\r\nHost: {address}\r\n{headers}Connection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    let (head, body) = response.split_once("\r\n\r\n").unwrap();
    let (status, headers) = head.split_once("\r\n").unwrap();
    (status.to_owned(), headers.to_lowercase(), body.to_owned())
}

/// The list at `address`.
async fn list(address: &str) -> Value {
    let (status, headers, body) = asked(address, "").await;
    assert_eq!(status, "HTTP/1.1 200 OK");
    assert!(headers.contains("content-type: application/json"), "{headers}");
    serde_json::from_str(&body).unwrap()
}

#[tokio::test]
async fn the_list_names_each_document_the_newest_change_first() {
    let scratch = Scratch::new("list-names");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let mut window = Client::open(&address, "new").await;
    window.hello(json!({"create": true, "name": "Thesis"})).await;
    let thesis = window.frame().await["result"]["doc"].clone();
    let listed = list(&address).await;
    assert_eq!(
        (&listed["app"], &listed["apps"]),
        (&json!("composes"), &json!(["composes"]))
    );
    let documents = listed["documents"].as_array().unwrap();
    assert_eq!(documents.len(), 2, "{listed}");
    let created = documents[0]["modified"].as_u64().unwrap();
    assert!(created > 1_700_000_000, "seconds since 1970: {created}");
    assert_eq!(
        documents[0],
        json!({"id": thesis, "app": "composes", "name": "Thesis", "modified": created, "online": 1})
    );
    // "letter" was made at 0, has no name and no window.
    assert_eq!(
        documents[1],
        json!({"id": &*LETTER, "app": "composes", "name": "", "modified": 0, "online": 0})
    );
}

#[tokio::test]
async fn a_document_that_cannot_be_opened_is_left_out_and_the_others_are_listed() {
    let scratch = Scratch::new("list-broken");
    seed(scratch.path());
    let working = scratch.path().join("Claudia");
    std::fs::write(working.join("No store.claudia"), "not a store\n").unwrap();
    // Its first step names it, and a line after it is damaged.
    let mut damaged = std::fs::read(working.join(format!("{LETTER}.claudia"))).unwrap();
    damaged.extend_from_slice(b"damaged\nmore\n");
    let other = String::from_utf8(damaged)
        .unwrap()
        .replace("00000000000000000000000000000009", "000000000000000000000000000000aa");
    std::fs::write(working.join("Damaged.claudia"), other).unwrap();
    let (address, _stop) = serve(scratch.path()).await;
    // Also once it is known that it cannot be.
    for _ in 0..2 {
        let listed = list(&address).await;
        let ids: Vec<_> = listed["documents"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| &one["id"])
            .collect();
        assert_eq!(ids, [&json!(&*LETTER)]);
    }
}

/// The front page says so to who types the name of one (Taiga #1215).
#[tokio::test]
async fn a_file_an_older_version_made_is_named_apart() {
    let scratch = Scratch::new("list-older");
    seed(scratch.path());
    let working = scratch.path().join("Claudia");
    std::fs::write(
        working.join("Thesis.claudia"),
        "{\"claudia\":3,\"kind\":\"document-store\"}\n",
    )
    .unwrap();
    std::fs::write(working.join("No store.claudia"), "not a store\n").unwrap();
    let (address, _stop) = serve(scratch.path()).await;
    let listed = list(&address).await;
    assert_eq!(listed["made_by_older_version"], json!(["Thesis"]));
    assert_eq!(listed["documents"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn an_empty_device_lists_nothing_and_still_says_its_app() {
    let scratch = Scratch::new("list-empty");
    let (address, _stop) = serve(scratch.path()).await;
    assert_eq!(
        list(&address).await,
        json!({"app": "composes", "apps": ["composes"], "documents": [], "made_by_older_version": []})
    );
}

/// Must not break: E18.2. The key risk of a list: a document's id is what opens it, and its name is the person's own
/// words, so no other web page in their browser may read them (D3099, D3101).
#[tokio::test]
async fn must_not_break_the_list_is_refused_to_another_web_page() {
    let scratch = Scratch::new("list-foreign");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let (status, headers, body) = asked(&address, "Origin: http://elsewhere.example\r\n").await;
    assert_eq!((status.as_str(), body.as_str()), ("HTTP/1.1 403 Forbidden", ""));
    assert!(!headers.contains("access-control"), "{headers}");
    let (status, headers, _) = asked(&address, &format!("Origin: http://{address}\r\n")).await;
    assert_eq!(status, "HTTP/1.1 200 OK");
    assert!(!headers.contains("access-control"), "{headers}");
}

//! A window's `WebSocket` and its `hello` (Taiga #1042, protocol 4 part 3b): the welcome, and the close codes of a
//! handshake refused (D3005).

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod common;
mod window_client;

use std::sync::atomic::{AtomicUsize, Ordering};

use common::Scratch;
use serde_json::json;
use window_client::{Client, LETTER, seed, serve};

#[tokio::test]
async fn a_hello_is_welcomed_with_the_document_the_author_and_the_window() {
    let scratch = Scratch::new("window-welcome");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let (_window, welcome) = Client::welcomed(&address, LETTER).await;
    assert_eq!(welcome["protocol"], json!(4));
    assert_eq!(welcome["supported"], json!([4]));
    assert_eq!(welcome["doc"], json!(LETTER));
    assert_eq!(
        welcome["user"],
        json!("Ana"),
        "the settings' author name, not the hello's user"
    );
    assert_eq!(welcome["app"], json!("composes"));
    assert_eq!(welcome["created"], json!(false));
    assert!(welcome["id"].is_u64(), "{welcome}");
}

/// The answer to the hello `params` sent to `id` of a program serving a data folder with "letter", and the close code
/// that follows it.
async fn refused(id: &str, frame: &str) -> (serde_json::Value, u16) {
    static TESTS: AtomicUsize = AtomicUsize::new(0);
    let scratch = Scratch::new(&format!("window-refused-{}", TESTS.fetch_add(1, Ordering::Relaxed)));
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let mut window = Client::open(&address, id).await;
    window.send_text(frame).await;
    let (code, frames) = window.closed().await;
    assert_eq!(frames.len(), 1, "{frames:?}");
    (frames[0].clone(), code)
}

fn hello(params: &str) -> String {
    format!(r#"{{"id": 1, "method": "hello", "params": {params}}}"#)
}

#[tokio::test]
async fn a_hello_of_another_protocol_is_refused_with_4426_whatever_else_it_says() {
    for params in [
        r#"{"protocol": 3, "user": "Ana", "password": "wrong"}"#,
        r#"{"user": "Ana", "password": ""}"#,
    ] {
        let (answer, code) = refused(LETTER, &hello(params)).await;
        assert_eq!(code, 4426, "{params}");
        assert_eq!(answer["id"], json!(1));
        assert_eq!(answer["error"]["code"], json!("unsupported_protocol"), "{params}");
    }
}

#[tokio::test]
async fn a_first_frame_that_is_no_hello_is_refused_with_4400() {
    for frame in [
        "not json",
        r#"{"id": 3, "method": "ping"}"#,
        &hello(r#"{"protocol": 4}"#),
    ] {
        let (answer, code) = refused(LETTER, frame).await;
        assert_eq!(code, 4400, "{frame}");
        assert_eq!(answer["ok"], json!(false));
        assert_eq!(answer["error"]["code"], json!("bad_request"), "{frame}");
    }
    let (answer, _) = refused(LETTER, r#"{"id": 3, "method": "ping"}"#).await;
    assert_eq!(answer["id"], json!(3));
    assert!(answer["error"]["message"].as_str().unwrap().contains("hello"));
}

#[tokio::test]
async fn a_hello_for_a_document_not_here_is_refused_with_4404_and_one_for_no_id_with_4400() {
    let ana = r#"{"protocol": 4, "user": "Ana", "password": ""}"#;
    let (answer, code) = refused("00000000000000aa-1", &hello(ana)).await;
    assert_eq!((answer["error"]["code"].clone(), code), (json!("not_found"), 4404));
    let (answer, code) = refused("Not-An-Id", &hello(ana)).await;
    assert_eq!((answer["error"]["code"].clone(), code), (json!("bad_request"), 4400));
}

#[tokio::test]
async fn a_hello_that_creates_is_welcomed_to_a_new_document_whatever_the_url_names() {
    let scratch = Scratch::new("window-create");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let mut window = Client::open(&address, "new").await;
    window.hello(json!({"create": true})).await;
    let welcome = window.frame().await["result"].clone();
    assert_eq!(welcome["created"], json!(true));
    let doc = welcome["doc"].as_str().unwrap().to_owned();
    assert_ne!(doc, LETTER);
    let (_again, opened) = Client::welcomed(&address, &doc).await;
    assert_eq!(opened["created"], json!(false));
}

#[tokio::test]
async fn a_window_that_says_no_hello_in_time_is_closed_with_4408_whatever_it_pings() {
    let scratch = Scratch::new("window-late");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let opened = std::time::Instant::now();
    let mut window = Client::open(&address, LETTER).await;
    for _ in 0..2 {
        window.ping().await;
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    }
    window.ping().await;
    let (code, _) = window.closed().await;
    assert_eq!(code, 4408);
    assert!(
        opened.elapsed() < std::time::Duration::from_secs(7),
        "{:?}",
        opened.elapsed()
    );
}

#[tokio::test]
async fn a_window_is_told_of_the_other_windows_of_its_author() {
    let scratch = Scratch::new("window-people");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let (_first, first) = Client::welcomed(&address, LETTER).await;
    assert_eq!(first["people"], json!([]));
    let (_second, second) = Client::welcomed(&address, LETTER).await;
    assert_ne!(first["id"], second["id"]);
    assert_eq!(
        second["people"],
        json!([{"id": first["id"], "user": "Ana", "color": first["color"]}])
    );
}

#[tokio::test]
async fn windows_are_closed_with_1001_when_the_program_stops_and_one_opening_then_too() {
    let scratch = Scratch::new("window-stop");
    seed(scratch.path());
    let (address, stop) = serve(scratch.path()).await;
    let (mut welcomed, _) = Client::welcomed(&address, LETTER).await;
    let mut waiting = Client::open(&address, LETTER).await;
    drop(stop);
    assert_eq!(welcomed.closed().await.0, 1001);
    assert_eq!(waiting.closed().await.0, 1001);
}

#[tokio::test]
async fn a_window_that_closes_is_answered_with_the_close_and_detached() {
    let scratch = Scratch::new("window-closes");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let (mut first, _) = Client::welcomed(&address, LETTER).await;
    first.close().await;
    assert!(matches!(
        first.next().await,
        window_client::Came::Closed(1000 | 1005, _)
    ));
    let (_second, second) = Client::welcomed(&address, LETTER).await;
    assert_eq!(second["people"], json!([]), "the first window is detached");
}

#[tokio::test]
async fn a_binary_first_frame_is_refused_with_4400() {
    let scratch = Scratch::new("window-binary-hello");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let mut window = Client::open(&address, LETTER).await;
    window.send_binary().await;
    let (code, frames) = window.closed().await;
    assert_eq!(code, 4400);
    assert_eq!(frames[0]["error"]["code"], json!("bad_request"));
}

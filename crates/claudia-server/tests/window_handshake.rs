//! A window's `WebSocket` and its `hello` (Taiga #1042, protocol 4 part 3b): the welcome, and the close codes of a
//! handshake refused (D3005).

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
#[expect(dead_code, reason = "the handshake tests send no ping after a hello")]
mod window_client;

use std::sync::atomic::{AtomicUsize, Ordering};

use claudia_server::documents::{DocumentToCreate, new_text};
use claudia_server::host::DocumentOverview;
use claudia_server::program::DocumentFolder;
use common::Scratch;
use serde_json::json;
use window_client::{Client, LETTER, hello_of, seed, serve, serve_once_free};

#[tokio::test]
async fn a_hello_is_welcomed_with_the_document_the_author_and_the_window() {
    let scratch = Scratch::new("window-welcome");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let (_window, welcome) = Client::welcomed(&address, &LETTER).await;
    assert_eq!(welcome["protocol"], json!(4));
    assert_eq!(welcome["supported"], json!([4]));
    assert_eq!(welcome["doc"], json!(&*LETTER));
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
        let (answer, code) = refused(&LETTER, &hello(params)).await;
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
        let (answer, code) = refused(&LETTER, frame).await;
        assert_eq!(code, 4400, "{frame}");
        assert_eq!(answer["ok"], json!(false));
        assert_eq!(answer["error"]["code"], json!("bad_request"), "{frame}");
    }
    let (answer, _) = refused(&LETTER, r#"{"id": 3, "method": "ping"}"#).await;
    assert_eq!(answer["id"], json!(3));
    assert!(answer["error"]["message"].as_str().unwrap().contains("hello"));
}

#[tokio::test]
async fn a_hello_for_a_document_not_here_is_refused_with_4404_and_one_for_no_id_with_4400() {
    let ana = &hello_of("Ana", &json!({})).to_string();
    let (answer, code) = refused("000000000000000000000000000000aa-1", &hello(ana)).await;
    assert_eq!((answer["error"]["code"].clone(), code), (json!("not_found"), 4404));
    let (answer, code) = refused("Not-An-Id", &hello(ana)).await;
    assert_eq!((answer["error"]["code"].clone(), code), (json!("bad_request"), 4400));
}

/// A document's URL in capitals is no document's id, and is not lowercased: it is a bad request, not a document that
/// is not here (D3114).
#[tokio::test]
async fn a_hello_to_a_document_id_in_capitals_is_refused_with_4400() {
    let ana = &hello_of("Ana", &json!({})).to_string();
    let (answer, code) = refused("00000000000000AA-1", &hello(ana)).await;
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
    assert_ne!(doc, &*LETTER);
    let (_again, opened) = Client::welcomed(&address, &doc).await;
    assert_eq!(opened["created"], json!(false));
}

/// The welcome to a window that creates a document with `hello`'s parameters at `address`.
async fn created(address: &str, hello: serde_json::Value) -> serde_json::Value {
    let mut window = Client::open(address, "new").await;
    window.hello(hello).await;
    window.frame().await["result"].clone()
}

/// Must not break: E18.2. The key risk of creating with names: what the person typed on the front page is theirs, so the
/// document keeps its name and theirs, also after claudia was restarted, whoever says hello then (D3097, D3098).
#[tokio::test]
async fn must_not_break_a_document_keeps_the_names_typed_as_it_was_created_after_a_restart() {
    let scratch = Scratch::new("window-names");
    seed(scratch.path());
    let (address, stop) = serve(scratch.path()).await;
    let hello = json!({"create": true, "user": " Cleo ", "name": " Thesis "});
    let welcome = created(&address, hello).await;
    assert_eq!((&welcome["name"], &welcome["user"]), (&json!("Thesis"), &json!("Cleo")));
    let doc = welcome["doc"].as_str().unwrap().to_owned();
    drop(stop);
    let (address, _stop) = serve_once_free(scratch.path()).await;
    let mut window = Client::open(&address, &doc).await;
    window.hello(json!({"user": "cleo "})).await;
    let again = window.frame().await["result"].clone();
    assert_eq!((&again["name"], &again["user"]), (&json!("Thesis"), &json!("Cleo")));
    let (_window, other) = Client::welcomed(&address, &LETTER).await;
    assert_eq!((&other["name"], &other["user"]), (&json!(""), &json!("Ana")));
}

/// Nobody could ever sign in to a document whose first user has no name, or a password too easy to guess is all that keeps
/// others out: it is said, and nothing is made.
#[tokio::test]
async fn a_document_is_created_only_by_somebody_with_a_name_and_a_good_password() {
    let scratch = Scratch::new("window-no-user");
    std::fs::create_dir_all(scratch.path()).unwrap();
    let (address, _stop) = serve(scratch.path()).await;
    for (hello, said) in [
        (json!({"create": true, "user": " "}), (4400, "bad_request")),
        (json!({"create": true, "password": "thesis"}), (4401, "weak_password")),
    ] {
        let mut window = Client::open(&address, "new").await;
        window.hello(hello).await;
        let (code, frames) = window.closed().await;
        assert_eq!((code, frames[0]["error"]["code"].as_str()), (said.0, Some(said.1)));
    }
    assert!(!scratch.path().join("documents").exists());
    let unnamed = created(&address, json!({"create": true, "name": "  "})).await;
    assert_eq!((&unnamed["name"], &unnamed["user"]), (&json!(""), &json!("Ana")));
}

#[tokio::test]
async fn a_name_longer_than_200_characters_is_refused_and_creates_nothing() {
    let scratch = Scratch::new("window-long-names");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let longest = "ü".repeat(200);
    let welcome = created(&address, json!({"create": true, "user": longest, "name": longest})).await;
    assert_eq!((&welcome["name"], &welcome["user"]), (&json!(longest), &json!(longest)));
    for field in ["user", "name"] {
        let mut window = Client::open(&address, "new").await;
        window.hello(json!({"create": true, field: "ü".repeat(201)})).await;
        let (code, frames) = window.closed().await;
        assert_eq!(
            (code, &frames[0]["error"]["code"]),
            (4400, &json!("bad_request")),
            "{field}"
        );
    }
    assert_eq!(std::fs::read_dir(scratch.path().join("documents")).unwrap().count(), 2);
}

#[tokio::test]
async fn a_window_is_told_of_the_other_windows_of_its_author() {
    let scratch = Scratch::new("window-people");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let (_first, first) = Client::welcomed(&address, &LETTER).await;
    assert_eq!(first["people"], json!([]));
    let (_second, second) = Client::welcomed(&address, &LETTER).await;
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
    let (mut welcomed, _) = Client::welcomed(&address, &LETTER).await;
    let mut waiting = Client::open(&address, &LETTER).await;
    drop(stop);
    assert_eq!(welcomed.closed().await.0, 1001);
    assert_eq!(waiting.closed().await.0, 1001);
}

#[tokio::test]
async fn a_window_that_closes_is_answered_with_the_close_and_detached() {
    let scratch = Scratch::new("window-closes");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let (mut first, _) = Client::welcomed(&address, &LETTER).await;
    first.close().await;
    assert!(matches!(
        first.next().await,
        window_client::Came::Closed(1000 | 1005, _)
    ));
    let (_second, second) = Client::welcomed(&address, &LETTER).await;
    assert_eq!(second["people"], json!([]), "the first window is detached");
}

#[tokio::test]
async fn a_binary_first_frame_is_refused_with_4400() {
    let scratch = Scratch::new("window-binary-hello");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let mut window = Client::open(&address, &LETTER).await;
    window.send_binary().await;
    let (code, frames) = window.closed().await;
    assert_eq!(code, 4400);
    assert_eq!(frames[0]["error"]["code"], json!("bad_request"));
}

/// Must not break: E18.2. The key risk of names in memory: a `{:?}` in a log line would write a person's own words into
/// it (coding standards §6).
#[test]
fn must_not_break_no_name_is_in_what_debug_prints() {
    let scratch = Scratch::new("handshake-debug");
    let wanted = DocumentToCreate {
        start: new_text(),
        name: "Thesis".to_owned(),
        user: "Cleo".to_owned(),
        password: "Pass-2027".to_owned(),
    };
    let overview = DocumentOverview {
        app: claudia_core::people::DocumentApp::Composes,
        name: Some("Thesis".to_owned()),
        changed: 7,
        windows: 1,
    };
    let folder = DocumentFolder::open(scratch.path(), scratch.path().join("Thesis.claudia")).unwrap();
    let printed = format!("{wanted:?} {overview:?} {folder:?}");
    for word in ["Thesis", "Cleo", "Pass-2027"] {
        assert!(!printed.contains(word), "{printed}");
    }
    // The rest is there, so that a log can still tell what it was.
    for told in ["DocumentToCreate", "changed: 7", "DocumentFolder", "opening: "] {
        assert!(printed.contains(told), "{told} in {printed}");
    }
}

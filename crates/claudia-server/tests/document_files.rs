//! A document's files over HTTP, `/api/docs/{id}/files`, as the front page asks for them and says which to go on with (Taiga
//! #1212, D3229).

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
#[expect(dead_code, reason = "these tests open no window")]
mod window_client;

use common::Scratch;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use window_client::{LETTER, seed, serve};

/// The answer to `method` on the files of `document` at `address`, with `headers` and `body`: its status and what it says.
async fn asked(address: &str, method: &str, document: &str, headers: &str, body: &str) -> (u16, Value) {
    let mut stream = TcpStream::connect(address).await.unwrap();
    let length = body.len();
    let request = format!(
        "{method} /api/docs/{document}/files HTTP/1.1\r\nHost: {address}\r\n{headers}Content-Length: {length}\r\nConnection: \
         close\r\n\r\n{body}"
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    let (head, body) = response.split_once("\r\n\r\n").unwrap();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    (status, serde_json::from_str(body).unwrap_or_default())
}

#[tokio::test]
async fn the_files_are_named_and_one_is_gone_on_with() {
    let scratch = Scratch::new("files-http");
    seed(scratch.path());
    let working = scratch.path().join("Claudia");
    let letter = format!("{LETTER}.claudia");
    // The device has worked on neither file: it goes on with none of them by itself.
    std::fs::remove_file(scratch.path().join("documents").join(&*LETTER).join("file.toml")).unwrap();
    std::fs::copy(working.join(&letter), working.join("Copy.claudia")).unwrap();
    let (address, _stop) = serve(scratch.path()).await;
    let (status, files) = asked(&address, "GET", &LETTER, "", "").await;
    assert_eq!(status, 200);
    let above = scratch.path().file_name().unwrap().to_str().unwrap();
    assert_eq!(
        files["folder"],
        json!(format!("{above}{}Claudia", std::path::MAIN_SEPARATOR))
    );
    assert_eq!(files["set_aside"], json!("Set aside"));
    let file = |name: &str| json!({"name": name, "modified": 0, "in_use": false});
    let mut named = files["files"].as_array().unwrap().clone();
    // The one is called by its id, another in every run.
    named.sort_by_key(|file| file["name"] != json!(letter));
    assert_eq!(named, [file(&letter), file("Copy.claudia")]);

    let choice = |open: &str| json!({"open": open, "set_aside": [letter]}).to_string();
    let missing = asked(&address, "POST", &LETTER, "", &choice("Other.claudia")).await;
    assert_eq!(missing, (409, json!({"error": "changed"})));
    let (status, _) = asked(&address, "POST", &LETTER, "", &choice("Copy.claudia")).await;
    assert_eq!(status, 204);
    assert!(working.join("Set aside").join(&letter).is_file());
    let (_, files) = asked(&address, "GET", &LETTER, "", "").await;
    assert_eq!(
        files["files"],
        json!([{"name": "Copy.claudia", "modified": 0, "in_use": true}])
    );
}

#[tokio::test]
async fn what_is_no_question_or_no_choice_is_refused() {
    let scratch = Scratch::new("files-http-refused");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    assert_eq!(asked(&address, "GET", "Thesis", "", "").await.0, 404);
    assert_eq!(
        asked(&address, "POST", "Thesis", "", "{\"open\": \"a\", \"set_aside\": []}")
            .await
            .0,
        404
    );
    for body in [
        "",
        "{}",
        "{\"open\": \"a\"}",
        "{\"open\": \"a\", \"set_aside\": [], \"delete\": true}",
    ] {
        assert_eq!(asked(&address, "POST", &LETTER, "", body).await.0, 400, "{body}");
    }
    let (status, files) = asked(&address, "GET", "000000000000000000000000000000ff-1", "", "").await;
    assert_eq!(
        (status, &files["files"]),
        (200, &json!([])),
        "a document that is not here has none"
    );
}

/// Must not break: E18.13. The key risk of a route that moves files: no other web page in the person's browser may use it.
#[tokio::test]
async fn must_not_break_another_web_page_can_neither_read_nor_move_files() {
    let scratch = Scratch::new("files-http-foreign");
    seed(scratch.path());
    let working = scratch.path().join("Claudia");
    let letter = format!("{LETTER}.claudia");
    std::fs::copy(working.join(&letter), working.join("Copy.claudia")).unwrap();
    let (address, _stop) = serve(scratch.path()).await;
    let elsewhere = "Origin: http://elsewhere.example\r\n";
    let choice = json!({"open": letter, "set_aside": ["Copy.claudia"]}).to_string();
    assert_eq!(asked(&address, "GET", &LETTER, elsewhere, "").await, (403, Value::Null));
    assert_eq!(
        asked(&address, "POST", &LETTER, elsewhere, &choice).await,
        (403, Value::Null)
    );
    assert!(working.join("Copy.claudia").exists() && !working.join("Set aside").exists());
}

/// Each refusal has a word of its own, by which the page tells the person what to do.
#[tokio::test]
async fn why_a_choice_is_refused_is_said() {
    let scratch = Scratch::new("files-http-why");
    seed(scratch.path());
    let working = scratch.path().join("Claudia");
    let letter = format!("{LETTER}.claudia");
    std::fs::copy(working.join(&letter), working.join("Copy.claudia")).unwrap();
    let mut damaged = std::fs::read(working.join(&letter)).unwrap();
    damaged.extend_from_slice(b"damaged\nmore\n");
    std::fs::write(working.join("Damaged.claudia"), damaged).unwrap();
    // In the way of the folder.
    std::fs::write(working.join("Set aside"), "a file").unwrap();
    let (address, _stop) = serve(scratch.path()).await;
    let choose = async |open: &str, others: &[&str]| {
        let body = json!({"open": open, "set_aside": others}).to_string();
        asked(&address, "POST", &LETTER, "", &body).await
    };
    let refused = |why: &str| (409, json!({"error": why}));
    assert_eq!(choose("Damaged.claudia", &[]).await, refused("cannot_be_opened"));
    assert_eq!(choose(&letter, &["Copy.claudia"]).await, refused("cannot_be_set_aside"));
    let (_window, _) = window_client::Client::welcomed(&address, &LETTER).await;
    assert_eq!(choose("Copy.claudia", &[]).await, refused("open_in_a_window"));
}

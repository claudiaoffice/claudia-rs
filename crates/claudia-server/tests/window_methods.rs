//! A welcomed window's requests (Taiga #1042): the methods of the first P2P cut, and every other method refused, as
//! not in this build when protocol 4 has it, as unknown when it does not.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod common;
mod window_client;

use common::Scratch;
use serde_json::json;
use window_client::{Client, LETTER, seed, serve};

#[tokio::test]
async fn a_method_of_protocol_4_not_in_the_cut_is_not_in_this_build_and_another_name_is_unknown() {
    let scratch = Scratch::new("window-not-in-build");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let (mut window, _) = Client::welcomed(&address, LETTER).await;
    for (id, method, code) in [
        (2, "undo", "not_in_this_build"),
        (3, "set_locale", "not_in_this_build"),
        (4, "lock", "not_in_this_build"),
        (5, "no_such_method", "unknown_method"),
        (6, "hello", "bad_request"),
    ] {
        window.request(id, method, json!({})).await;
        let answer = window.frame().await;
        assert_eq!(answer["id"], json!(id), "{method}");
        assert_eq!(answer["ok"], json!(false), "{method}");
        assert_eq!(answer["error"]["code"], json!(code), "{method}");
    }
}

#[tokio::test]
async fn a_frame_that_is_no_request_is_refused_and_the_window_stays_open() {
    let scratch = Scratch::new("window-malformed");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let (mut window, _) = Client::welcomed(&address, LETTER).await;
    window.send_text("not json").await;
    let answer = window.frame().await;
    assert_eq!(answer["id"], json!(null));
    assert_eq!(answer["error"]["code"], json!("bad_request"));
    window.send_text(r#"{"id": "x", "params": {}}"#).await;
    assert_eq!(window.frame().await["id"], json!("x"));
    window.request(9, "undo", json!({})).await;
    assert_eq!(window.frame().await["id"], json!(9), "still open");
}

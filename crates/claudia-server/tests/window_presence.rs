//! Presence between two windows of one device, through the program (D3107): protocol 4's `held` and
//! `people`, each the window's whole set, and a window that types sees no mark of its own lock (D3120).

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
#[expect(dead_code, reason = "the presence tests close no window and wait for no close")]
mod window_client;

use common::Scratch;
use serde_json::{Value, json};
use window_client::{Client, LETTER, seed, serve};

/// The id of the character of opening 9 counted `counter`, as protocol 4 names it.
fn id(counter: u64) -> Value {
    json!([LETTER.opening(), counter])
}

/// The frames `window` is sent until the answer to request `id`, which comes last.
async fn until_answer(window: &mut Client, id: i64) -> Vec<Value> {
    let mut frames = Vec::new();
    loop {
        let frame = window.frame().await;
        let answered = frame["id"] == json!(id);
        frames.push(frame);
        if answered {
            return frames;
        }
    }
}

/// The data of the event `name` among `frames`.
fn event<'a>(frames: &'a [Value], name: &str) -> Option<&'a Value> {
    frames
        .iter()
        .find(|frame| frame["event"] == json!(name))
        .map(|frame| &frame["data"])
}

#[tokio::test]
async fn the_other_window_is_sent_the_held_words_and_the_one_that_types_is_not() {
    let scratch = Scratch::new("window-presence-held");
    let i = seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let (mut first, _) = Client::welcomed(&address, &LETTER).await;
    let (mut second, _) = Client::welcomed(&address, &LETTER).await;
    first
        .request(2, "replace_text", json!({"after": id(i.counter), "text": "!"}))
        .await;
    let typed = until_answer(&mut first, 2).await;
    assert_eq!(event(&typed, "held"), None, "no mark of its own lock: {typed:?}");
    // The second window learns it by its next answer: the document host sent the event before it.
    second.request(3, "ping", json!({})).await;
    let told = until_answer(&mut second, 3).await;
    let held = event(&told, "held").expect("the held words");
    assert_eq!(
        held,
        &json!({"items": [{
            "id": "~1",
            "user": "Ana",
            "own_window": true,
            "after": id(i.counter - 2),
            "char_range": {"from": id(i.counter - 1), "to": id(i.counter)},
        }]}),
        "the paragraph's break, then \"Hi\""
    );
    let (mut third, _) = Client::welcomed(&address, &LETTER).await;
    let after_welcome = third.frame().await;
    assert_eq!(after_welcome["event"], json!("held"), "{after_welcome}");
    assert_eq!(&after_welcome["data"], held);
}

#[tokio::test]
async fn the_other_window_is_sent_where_a_window_looks_and_what_it_selects() {
    let scratch = Scratch::new("window-presence-people");
    let i = seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let (mut first, _) = Client::welcomed(&address, &LETTER).await;
    let (mut second, welcome) = Client::welcomed(&address, &LETTER).await;
    first.request(2, "look", json!({"at": id(i.counter)})).await;
    until_answer(&mut first, 2).await;
    let selection = json!({"from": id(i.counter - 1), "to": id(i.counter)});
    first
        .request(3, "presence", json!({"regions": [{"text": selection}]}))
        .await;
    until_answer(&mut first, 3).await;
    first.request(4, "ping", json!({})).await;
    until_answer(&mut first, 4).await;
    second.request(5, "ping", json!({})).await;
    let told = until_answer(&mut second, 5).await;
    let people: Vec<&Value> = told
        .iter()
        .filter(|frame| frame["event"] == json!("people"))
        .map(|frame| &frame["data"])
        .collect();
    let first_id = (welcome["id"].as_u64().unwrap() - 1).to_string();
    let caret = json!({"after": id(i.counter)});
    assert_eq!(
        people,
        [
            &json!({"items": [{"id": first_id, "user": "Ana", "own_window": true, "caret": caret, "selection": null}]}),
            &json!({"items": [{"id": first_id, "user": "Ana", "own_window": true, "caret": caret, "selection": selection}]}),
        ]
    );
}

//! Inviting somebody and coming in with a one-time code through a window, as protocol 4 says it (Taiga #1214, D3210). Who gets in
//! is tested between devices, in `tests/syncing/invited.rs`.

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
#[expect(dead_code, reason = "these tests send only requests, and wait for no close")]
mod window_client;

use common::Scratch;
use serde_json::{Value, json};
use window_client::{Client, LETTER, hello_of, seed, serve, serve_once_free};

/// The answer to `method` with `params`, after the events that came before it, by name.
async fn ask(window: &mut Client, method: &str, params: Value) -> (Value, Vec<String>) {
    window.request(7, method, params).await;
    let mut events = Vec::new();
    loop {
        let frame = window.frame().await;
        match frame["event"].as_str() {
            Some(event) => events.push(event.to_owned()),
            None => return (frame, events),
        }
    }
}

/// The code of the error `method` is refused with.
async fn refused(window: &mut Client, method: &str, params: Value) -> Value {
    let (answer, _) = ask(window, method, params).await;
    assert_eq!(answer["ok"], json!(false), "{method}: {answer}");
    answer["error"]["code"].clone()
}

/// The code Ana is told for `method` with `params`: two groups of four.
async fn code(window: &mut Client, method: &str, params: Value) -> String {
    let (answer, events) = ask(window, method, params).await;
    assert!(events.contains(&"roster_changed".to_owned()), "{events:?}");
    let code = answer["result"]["code"].as_str().unwrap_or_default().to_owned();
    assert_eq!((code.len(), code.chars().nth(4)), (9, Some('-')), "{answer}");
    code
}

async fn roster(window: &mut Client) -> Value {
    ask(window, "roster", json!({})).await.0["result"].clone()
}

/// What Ben's hello with `code` is answered at `address`, and his window.
async fn bens_hello(address: &str, code: &str) -> (Client, Value) {
    let mut window = Client::open(address, &LETTER).await;
    let hello = hello_of("Ben", &json!({"one_time_code": code, "password": "Garden-2028"}));
    window.request(1, "hello", hello).await;
    let answer = window.frame().await;
    (window, answer)
}

#[tokio::test]
async fn ana_invites_ben_through_her_window_and_he_comes_in_through_his() {
    let scratch = Scratch::new("window-inviting");
    seed(scratch.path());
    let (address, stop) = serve(scratch.path()).await;
    let (mut anas, _) = Client::welcomed(&address, &LETTER).await;
    let lost = code(&mut anas, "add_user", json!({"user": "Ben", "role": "viewer"})).await;
    let ana = json!({"user": "Ana", "role": "owner", "state": "user"});
    let invited = json!({"user": "Ben", "role": "viewer", "state": "invited"});
    assert_eq!(roster(&mut anas).await, json!([ana, invited]));
    let new = code(&mut anas, "new_code", json!({"user": "ben"})).await;
    assert_ne!(new, lost);
    // On her laptop he is told that she has it open, and his code stays good.
    let (_, answer) = bens_hello(&address, &new).await;
    assert_eq!(answer["error"]["code"], json!("signed_in_as_another"), "{answer}");
    drop((anas, stop));

    let (address, stop) = serve_once_free(scratch.path()).await;
    for (tried, why) in [
        (lost.as_str(), "code_replaced"),
        ("AAAA-AAAA", "code_wrong"),
        ("no code", "code_wrong"),
    ] {
        let (_, answer) = bens_hello(&address, tried).await;
        assert_eq!(answer["error"]["code"], json!(why), "{tried}: {answer}");
    }
    let (mut bens, answer) = bens_hello(&address, &new).await;
    let welcome = &answer["result"];
    assert_eq!(
        (&welcome["user"], &welcome["role"]),
        (&json!("Ben"), &json!("viewer")),
        "{answer}"
    );
    assert_eq!(welcome.get("out"), None);
    let typing = json!({"after": null, "text": "x"});
    for (method, params) in [
        ("replace_text", typing),
        ("log", json!({})),
        ("add_user", json!({"user": "Carol", "role": "editor"})),
        ("new_code", json!({"user": "Ben"})),
    ] {
        assert_eq!(refused(&mut bens, method, params).await, json!("forbidden"), "{method}");
    }
    let unconfirmed = json!({"user": "Ben", "role": "viewer", "state": "unconfirmed"});
    assert_eq!(roster(&mut bens).await, json!([ana, unconfirmed]));
    let (_, answer) = bens_hello(&address, &new).await;
    assert_eq!(answer["error"]["code"], json!("code_used"), "{answer}");
    drop((bens, stop));

    let (address, _stop) = serve_once_free(scratch.path()).await;
    let (mut anas, _) = Client::welcomed(&address, &LETTER).await;
    let ben = json!({"user": "Ben", "role": "viewer", "state": "user"});
    assert_eq!(roster(&mut anas).await, json!([ana, ben]));
}

#[tokio::test]
async fn an_invitation_that_can_not_be_made_says_why() {
    let scratch = Scratch::new("window-inviting-refused");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let (mut anas, _) = Client::welcomed(&address, &LETTER).await;
    let editor = |name: &str| json!({"user": name, "role": "editor"});
    code(&mut anas, "add_user", editor("Ben")).await;
    for (method, params, why) in [
        ("add_user", editor("BEN"), "name_taken"),
        ("add_user", editor(" "), "bad_request"),
        ("add_user", json!({"user": "Carol", "role": "owner"}), "forbidden"),
        ("add_user", json!({"user": "Carol"}), "bad_request"),
        ("new_code", json!({"user": "Carol"}), "not_found"),
        ("new_code", json!({}), "bad_request"),
    ] {
        assert_eq!(
            refused(&mut anas, method, params.clone()).await,
            json!(why),
            "{method} {params}"
        );
    }
}

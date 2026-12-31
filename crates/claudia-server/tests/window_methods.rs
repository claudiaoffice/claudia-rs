//! A welcomed window's requests (Taiga #1042): the methods of the first P2P cut, and every other method refused, as
//! not in this build when protocol 4 has it, as unknown when it does not.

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
#[expect(dead_code, reason = "the methods tests close no window and wait for no close")]
mod window_client;

use common::Scratch;
use serde_json::{Value, json};
use window_client::{Client, LETTER, seed, seed_text, serve};

#[tokio::test]
async fn a_method_of_protocol_4_not_in_the_cut_is_not_in_this_build_and_another_name_is_unknown() {
    let scratch = Scratch::new("window-not-in-build");
    seed(scratch.path());
    let (address, _stop) = serve(scratch.path()).await;
    let (mut window, _) = Client::welcomed(&address, &LETTER).await;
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
    let (mut window, _) = Client::welcomed(&address, &LETTER).await;
    window.send_text("not json").await;
    let answer = window.frame().await;
    assert_eq!(answer["id"], json!(null));
    assert_eq!(answer["error"]["code"], json!("bad_request"));
    window.send_text(r#"{"id": "x", "params": {}}"#).await;
    assert_eq!(window.frame().await["id"], json!("x"));
    window.request(9, "undo", json!({})).await;
    assert_eq!(window.frame().await["id"], json!(9), "still open");
}

/// A window welcomed to "letter", which reads "Hi", and the id of its "i" as protocol 4 names it.
async fn letter(test: &str) -> (Scratch, tokio::sync::oneshot::Sender<()>, Client, serde_json::Value) {
    let scratch = Scratch::new(test);
    let i = seed(scratch.path());
    let (address, stop) = serve(scratch.path()).await;
    let (window, _) = Client::welcomed(&address, &LETTER).await;
    (scratch, stop, window, json!([LETTER.opening(), i.counter]))
}

#[tokio::test]
async fn ping_answers_the_version_and_the_branch() {
    let (_scratch, _stop, mut window, _) = letter("window-ping").await;
    window.request(2, "ping", json!({})).await;
    let answer = window.frame().await;
    assert_eq!(answer["ok"], json!(true), "{answer}");
    assert_eq!(answer["result"]["branch"], json!("main"));
    assert!(
        answer["result"]["version"]
            .as_str()
            .unwrap()
            .starts_with(&format!("{}:", LETTER.opening()))
    );
}

#[tokio::test]
async fn replace_text_sends_its_text_event_with_its_cause_then_answers_with_a_provisional_cursor() {
    let (_scratch, _stop, mut window, i) = letter("window-replace").await;
    window
        .request(7, "replace_text", json!({"after": i, "text": "!"}))
        .await;
    let event = window.frame().await;
    assert_eq!(event["event"], json!("text"), "{event}");
    assert_eq!(event["data"]["cause"], json!(7));
    assert_eq!(event["data"]["operations"][0]["op"], json!("insert"));
    assert_eq!(event["data"]["operations"][0]["after"], i);
    assert_eq!(event["data"]["operations"][0]["chunk"]["series"], json!("~1"));
    assert_eq!(event["data"]["operations"][0]["chunk"]["text"], json!("!"));
    let answer = window.frame().await;
    assert_eq!(answer["id"], json!(7));
    assert_eq!(answer["result"]["cursor"], json!(["~1", 1]), "{answer}");
    assert_eq!(answer["result"]["waiting"], json!(false));
    window
        .request(8, "replace_text", json!({"after": ["~1", 1], "text": "?"}))
        .await;
    assert_eq!(window.frame().await["event"], json!("text"));
    assert_eq!(window.frame().await["result"]["cursor"], json!(["~1", 2]));
}

#[tokio::test]
async fn replace_text_refuses_what_names_no_character_or_is_too_long() {
    let (_scratch, _stop, mut window, i) = letter("window-replace-refused").await;
    let too_long = "x".repeat(32_768);
    for (id, params, code) in [
        (2, json!({"after": ["ZZ", 1], "text": "!"}), "bad_request"),
        (
            3,
            json!({"after": ["000000000000000000000000000000aa", 4], "text": "!"}),
            "not_found",
        ),
        (4, json!({"after": ["~9", 1], "text": "!"}), "not_found"),
        (5, json!({"after": i, "text": too_long}), "bad_request"),
        (6, json!({"after": i}), "bad_request"),
    ] {
        window.request(id, "replace_text", params).await;
        let answer = window.frame().await;
        assert_eq!(answer["id"], json!(id));
        assert_eq!(answer["error"]["code"], json!(code), "{answer}");
    }
}

#[tokio::test]
async fn a_look_inside_the_held_words_is_answered_and_keeps_the_session() {
    let (_scratch, _stop, mut window, i) = letter("window-look").await;
    window
        .request(2, "replace_text", json!({"after": i, "text": "!"}))
        .await;
    window.frame().await;
    window.frame().await;
    let h = json!([i[0], i[1].as_u64().unwrap() - 1]);
    window.request(3, "look", json!({"at": h})).await;
    assert_eq!(window.frame().await, json!({"id": 3, "ok": true, "result": {}}));
    window
        .request(4, "replace_text", json!({"after": ["~1", 1], "text": "?"}))
        .await;
    window.frame().await;
    assert_eq!(
        window.frame().await["result"]["cursor"],
        json!(["~1", 2]),
        "the same session"
    );
    window.request(5, "look", json!({"at": ["no", 1]})).await;
    assert_eq!(window.frame().await["error"]["code"], json!("bad_request"));
    window.request(6, "look", json!({})).await;
    assert_eq!(window.frame().await["error"]["code"], json!("bad_request"));
}

#[tokio::test]
async fn a_look_out_of_the_held_words_ends_the_session_and_its_names_come_before_the_answer() {
    let scratch = Scratch::new("window-look-out");
    let first = seed_text(scratch.path(), "Hi you all", 1);
    let (address, _stop) = serve(scratch.path()).await;
    let (mut window, _) = Client::welcomed(&address, &LETTER).await;
    let series = LETTER.opening();
    let last = json!([series, first.counter + 9]);
    window
        .request(2, "replace_text", json!({"after": last, "text": "!"}))
        .await;
    window.frame().await;
    window.frame().await;
    window.request(3, "look", json!({"at": [series, first.counter]})).await;
    let named = window.frame().await;
    assert_eq!(named["event"], json!("named"), "{named}");
    assert_eq!(named["data"]["series"], json!("~1"));
    let command = window.frame().await;
    assert_eq!(command["event"], json!("command"), "{command}");
    assert_eq!(
        command["data"].get("cause"),
        None,
        "no request of the window's typed it: {command}"
    );
    assert_eq!(window.frame().await, json!({"id": 3, "ok": true, "result": {}}));
}

#[tokio::test]
async fn presence_takes_a_selection_and_refuses_too_many_regions() {
    let (_scratch, _stop, mut window, i) = letter("window-presence").await;
    let text = json!({"text": {"from": i, "to": i}});
    window.request(2, "presence", json!({"regions": [text]})).await;
    assert_eq!(window.frame().await["result"], json!({}));
    window.request(3, "presence", json!({"regions": []})).await;
    assert_eq!(window.frame().await["result"], json!({}));
    let many: Vec<_> = (0..17).map(|_| text.clone()).collect();
    window.request(4, "presence", json!({"regions": many})).await;
    assert_eq!(window.frame().await["error"]["code"], json!("bad_request"));
    window
        .request(
            5,
            "presence",
            json!({"regions": [{"text": {"from": ["?", 1], "to": i}}]}),
        )
        .await;
    assert_eq!(window.frame().await["error"]["code"], json!("bad_request"));
}

#[tokio::test]
async fn paragraphs_end_the_live_session_first_and_name_only_real_ids() {
    let (_scratch, _stop, mut window, i) = letter("window-paragraphs").await;
    window.request(2, "paragraphs", json!({})).await;
    let answer = window.frame().await;
    let paragraphs = &answer["result"]["paragraphs"];
    assert_eq!(paragraphs.as_array().unwrap().len(), 1, "{answer}");
    assert_eq!(paragraphs[0]["chunks"][0]["text"], json!("Hi"));
    window
        .request(3, "replace_text", json!({"after": i, "text": "!"}))
        .await;
    window.frame().await;
    window.frame().await;
    window.request(4, "paragraphs", json!({})).await;
    assert_eq!(window.frame().await["event"], json!("named"));
    assert_eq!(window.frame().await["event"], json!("command"));
    let answer = window.frame().await;
    assert_eq!(answer["id"], json!(4));
    let chunks = &answer["result"]["paragraphs"][0]["chunks"];
    let text: String = chunks
        .as_array()
        .unwrap()
        .iter()
        .map(|chunk| chunk["text"].as_str().unwrap())
        .collect();
    assert_eq!(text, "Hi!");
    assert!(
        chunks
            .as_array()
            .unwrap()
            .iter()
            .all(|chunk| chunk["series"] != json!("~1"))
    );
}

/// `branches` on a device that never met another: main alone, where the window works (Taiga #1063).
#[tokio::test]
async fn branches_list_main_active_on_a_lone_device() {
    let (_scratch, _stop, mut window, _) = letter("window-branches").await;
    window.request(2, "branches", json!({})).await;
    let answer = window.frame().await;
    assert_eq!(
        answer["result"],
        json!([{"id": "main", "kind": "main", "label": "main", "active": true, "forked_from": null, "head": null}]),
        "{answer}"
    );
}

#[tokio::test]
async fn snapshot_is_composes_state_with_the_text() {
    let (_scratch, _stop, mut window, _) = letter("window-snapshot").await;
    window.request(2, "snapshot", json!({})).await;
    let answer = window.frame().await;
    assert_eq!(answer["result"]["app"], json!("composes"), "{answer}");
    assert_eq!(answer["result"]["branch"], json!("main"));
    assert_eq!(answer["result"]["state"]["app"], json!("composes"));
    assert_eq!(
        answer["result"]["state"]["paragraphs"][0]["chunks"][0]["text"],
        json!("Hi")
    );
    assert_eq!(answer["result"]["state"]["proposals"], json!([]));
    assert_eq!(answer["result"]["state"]["page"], default_page());
}

/// The page nobody changed: A4 upright, 2.5 cm on every side.
fn default_page() -> Value {
    json!({"width": 595_276, "height": 841_890, "orientation": "portrait",
           "margins": [70_866, 70_866, 70_866, 70_866], "page_numbers": false})
}

#[tokio::test]
async fn set_page_changes_the_page_for_every_window_and_page_and_snapshot_give_it() {
    let (_scratch, _stop, mut window, address) = letter_at("window-page").await;
    let (mut other, _) = Client::welcomed(&address, &LETTER).await;
    window.request(2, "page", json!({})).await;
    assert_eq!(
        window.frame().await,
        json!({"id": 2, "ok": true, "result": default_page()})
    );
    // The long side first, as a window may well send it.
    let chosen = json!({"width": 595_276, "height": 419_528, "orientation": "landscape",
                        "margins": [1, 2, 3, 4], "page_numbers": true});
    let a5 = json!({"width": 419_528, "height": 595_276, "orientation": "landscape",
                    "margins": [1, 2, 3, 4], "page_numbers": true});
    window.request(3, "set_page", json!({"setup": chosen})).await;
    let told = json!({"event": "page", "data": {"setup": a5}});
    assert_eq!(window.frame().await, told);
    let line = window.frame().await;
    assert_eq!(line["event"], json!("command"), "{line}");
    assert_eq!(line["data"]["cause"], json!(3));
    assert_eq!(line["data"]["description"], json!({"kind": "changed_page"}));
    let answer = window.frame().await;
    assert_eq!((&answer["id"], &answer["ok"]), (&json!(3), &json!(true)), "{answer}");
    assert_eq!(
        answer["result"],
        json!({"version": line["data"]["version"], "waiting": false})
    );
    assert_eq!(other.frame().await, told);
    assert_eq!(other.frame().await["data"]["cause"], json!(null));
    other.request(2, "page", json!({})).await;
    assert_eq!(other.frame().await["result"], a5);
    other.request(3, "snapshot", json!({})).await;
    assert_eq!(other.frame().await["result"]["state"]["page"], a5);
}

#[tokio::test]
async fn a_page_that_cannot_be_printed_is_refused_with_its_reason_and_the_page_stays() {
    let (_scratch, _stop, mut window, _) = letter_at("window-bad-page").await;
    let with = |changes: Value| {
        let mut setup = default_page();
        for (field, value) in changes.as_object().unwrap() {
            setup[field] = value.clone();
        }
        json!({ "setup": setup })
    };
    for (id, params, code) in [
        (2, with(json!({"width": 60_000})), "paper_size"),
        (3, with(json!({"height": 4_000_000})), "paper_size"),
        (4, with(json!({"margins": [0, 300_000, 0, 300_000]})), "no_room"),
        (5, with(json!({"width": 595_276.5})), "bad_request"),
        (6, with(json!({"width": -1})), "bad_request"),
        (7, with(json!({"paper": "a4"})), "bad_request"),
        (8, json!({}), "bad_request"),
    ] {
        window.request(id, "set_page", params).await;
        let answer = window.frame().await;
        assert_eq!((&answer["id"], &answer["ok"]), (&json!(id), &json!(false)), "{answer}");
        assert_eq!(answer["error"]["code"], json!(code), "{answer}");
    }
    window.request(9, "page", json!({})).await;
    assert_eq!(window.frame().await["result"], default_page());
}

/// Must not break: E18.10. The key risk of asking for the page: it ends what somebody is typing, or the snapshot misses it.
#[tokio::test]
async fn must_not_break_page_and_snapshot_end_no_typing_and_have_its_words() {
    let (_scratch, _stop, mut window, i) = letter("window-asks-typing").await;
    window
        .request(2, "replace_text", json!({"after": i, "text": "!"}))
        .await;
    assert_eq!(window.frame().await["event"], json!("text"));
    assert_eq!(window.frame().await["id"], json!(2));
    window.request(3, "page", json!({})).await;
    assert_eq!(window.frame().await["id"], json!(3), "no event came before");
    window.request(4, "snapshot", json!({})).await;
    let answer = window.frame().await;
    assert_eq!(answer["id"], json!(4), "no event came before");
    let chunks = &answer["result"]["state"]["paragraphs"][0]["chunks"];
    let text: String = chunks
        .as_array()
        .unwrap()
        .iter()
        .map(|chunk| chunk["text"].as_str().unwrap())
        .collect();
    assert_eq!(text, "Hi!");
    window
        .request(5, "replace_text", json!({"after": ["~1", 1], "text": "!"}))
        .await;
    assert_eq!(window.frame().await["event"], json!("text"), "the same session goes on");
}

/// A window welcomed to "letter", as [`letter`], and the address of its program.
async fn letter_at(test: &str) -> (Scratch, tokio::sync::oneshot::Sender<()>, Client, String) {
    let scratch = Scratch::new(test);
    seed(scratch.path());
    let (address, stop) = serve(scratch.path()).await;
    let (window, _) = Client::welcomed(&address, &LETTER).await;
    (scratch, stop, window, address)
}

#[tokio::test]
async fn a_binary_frame_is_refused_a_ping_answered_and_a_region_of_no_text_passed_over() {
    let (_scratch, _stop, mut window, i) = letter("window-frames").await;
    window.send_binary().await;
    let answer = window.frame().await;
    assert_eq!(
        (answer["id"].clone(), answer["error"]["code"].clone()),
        (json!(null), json!("bad_request"))
    );
    window.ping().await;
    let regions = json!([{"style": "body"}, {"text": {"from": i, "to": i}}]);
    window.request(2, "presence", json!({"regions": regions})).await;
    assert_eq!(window.frame().await, json!({"id": 2, "ok": true, "result": {}}));
}

#[tokio::test]
async fn the_limits_themselves_are_taken_and_a_frame_of_megabytes_is_read() {
    let (_scratch, _stop, mut window, i) = letter("window-limits").await;
    let text = json!({"text": {"from": i, "to": i}});
    let sixteen: Vec<_> = (0..16).map(|_| text.clone()).collect();
    window.request(2, "presence", json!({"regions": sixteen})).await;
    assert_eq!(window.frame().await["result"], json!({}));
    // As many characters as one request may put in pass the check: after a character not here, the document host
    // refuses them for that, quickly, rather than typing them.
    let nowhere = json!(["000000000000000000000000000000aa", 4]);
    window
        .request(3, "replace_text", json!({"after": nowhere, "text": "x".repeat(32_767)}))
        .await;
    assert_eq!(window.frame().await["error"]["code"], json!("not_found"));
    // Two megabytes in one frame, within protocol 3's 16 MiB: read, and refused for what it says.
    let padding = "y".repeat(2 * 1024 * 1024);
    window.request(4, "undo", json!({"padding": padding})).await;
    assert_eq!(window.frame().await["error"]["code"], json!("not_in_this_build"));
}

/// Must not break: E18.2. The history a window draws is what `log` answers, and each step made after it a `command`
/// event: with neither, "History & Chat" stays empty while the text changes.
#[tokio::test]
async fn must_not_break_log_gives_the_lines_of_the_history_and_a_command_event_the_next() {
    let (_scratch, _stop, mut window, i) = letter("window-log").await;
    window
        .request(2, "replace_text", json!({"after": i, "text": "!"}))
        .await;
    window.frame().await;
    window.frame().await;
    window.request(3, "log", json!({})).await;
    let answer = window.frame().await;
    assert_eq!(answer["id"], json!(3), "the live session goes on: {answer}");
    let entries = answer["result"].as_array().unwrap();
    assert_eq!(entries.len(), 2, "{answer}");
    let hi = json!({
        "step": format!("{}-2", LETTER.opening()),
        "origin": "do",
        "author": "Ana",
        "time": "1970-01-01T00:00:00Z",
        "description": {"kind": "typed", "words": {"text": "Hi", "cut": false}},
        "of": null,
        "redacted": false,
    });
    assert_eq!(entries[1], hi);
    window.request(4, "paragraphs", json!({})).await;
    assert_eq!(window.frame().await["event"], json!("named"));
    let command = window.frame().await;
    assert_eq!(command["event"], json!("command"));
    assert_eq!(command["data"]["author"], json!("Ana"));
    assert_eq!(command["data"]["description"]["words"]["text"], json!("!"));
    window.frame().await;
    window.request(5, "log", json!({"limit": 1})).await;
    let newest = &window.frame().await["result"];
    assert_eq!(newest.as_array().unwrap().len(), 1, "{newest}");
    assert_eq!(newest[0]["step"], command["data"]["step"]);
    assert_eq!(newest[0]["time"], command["data"]["time"]);
}

#[tokio::test]
async fn log_refuses_a_limit_it_does_not_give() {
    let (_scratch, _stop, mut window, _) = letter("window-log-limit").await;
    for (id, limit, ok) in [(2, 0, false), (3, 1, true), (4, 5000, true), (5, 5001, false)] {
        window.request(id, "log", json!({"limit": limit})).await;
        let answer = window.frame().await;
        assert_eq!(answer["ok"], json!(ok), "{limit}: {answer}");
        if !ok {
            assert_eq!(answer["error"]["code"], json!("bad_request"));
        }
    }
    window.request(6, "log", json!({"limit": "all"})).await;
    assert_eq!(window.frame().await["error"]["code"], json!("bad_request"));
}

#[tokio::test]
async fn roster_names_the_users_of_the_document_with_what_they_may_do() {
    let (_scratch, _stop, mut window, _) = letter("window-roster").await;
    window.request(2, "roster", json!({})).await;
    assert_eq!(
        window.frame().await["result"],
        json!([{"user": "Ana", "role": "owner", "state": "user"}])
    );
}

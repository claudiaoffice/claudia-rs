//! Exports over a real `WebSocket` with the made-up format of slides, which loses something: when a file is made, told, held and
//! forgotten, and that the window goes on meanwhile. What a Word file holds is tested in `tests/export_files.rs`.

use std::time::Duration;

use claudia_document_file::JsonLinesStore;
use serde_json::json;

use super::super::tests::{Scratch, Served, Socket, created, frame, hello, send, serve, until_closed};
use super::*;
use crate::documents::Documents;
use crate::exports::ExportLimits;
use crate::logged::Logged;
use crate::office_files::OfficeFileFormat;
use crate::office_files::made_up_slides::SlidesFormat;

/// What a later story adds: one entry.
const SLIDES: &[OfficeFileFormat] = &[OfficeFileFormat::of::<SlidesFormat>()];

/// A document of Ana's open in a window, on a device that exports slides within limits.
struct Talk {
    served: Served<JsonLinesStore>,
    exports: Arc<Exports>,
    window: Socket,
    id: String,
    /// The first paragraph break.
    paragraph: Value,
    _scratch: Scratch,
}

/// The limits of the program, but that a computer busy with other tests may take its time.
fn as_the_program() -> ExportLimits {
    ExportLimits {
        make_for: Duration::from_hours(1),
        ..ExportLimits::default()
    }
}

impl Talk {
    /// The document reads `text`.
    async fn reads(test: &str, text: &str, limits: ExportLimits) -> Self {
        let scratch = Scratch::new(&format!("window-export-{test}"));
        let mut exports = None;
        let served = serve(Documents::new(scratch.data()), false, |windows| {
            let windows = windows.with_exports(Exports::new(limits, SLIDES));
            exports = Some(windows.exports());
            windows
        });
        let mut window = hello(&served.address, "new", json!({"create": true, "name": "Secret plan"})).await;
        let (id, paragraph) = created(&mut window).await;
        let mut talk = Self {
            served,
            exports: exports.unwrap(),
            window,
            id,
            paragraph,
            _scratch: scratch,
        };
        talk.types(90, text).await;
        talk
    }

    /// Types `text` at the head of the document in the request `id`, and reads on until it is answered.
    async fn types(&mut self, id: u32, text: &str) {
        let edit = json!({"after": self.paragraph, "text": text});
        send(
            &mut self.window,
            json!({"id": id, "method": "replace_text", "params": edit}),
        )
        .await;
        assert_eq!(self.answer(id).await["ok"], true);
    }

    async fn asks(&mut self, id: u32, method: &str, params: Value) {
        send(&mut self.window, json!({"id": id, "method": method, "params": params})).await;
    }

    async fn exports(&mut self, id: u32) {
        self.asks(id, "export_office", json!({"format": "odt"})).await;
    }

    /// The next answer, which is to the request `id`; events are passed over.
    async fn answer(&mut self, id: u32) -> Value {
        loop {
            let frame = frame(&mut self.window).await;
            if frame.get("id").is_some() {
                assert_eq!(frame["id"], json!(id), "{frame}");
                return frame;
            }
        }
    }

    /// The code the request `id` is refused with, the next to be answered.
    async fn refusal(&mut self, id: u32) -> Value {
        self.answer(id).await["error"]["code"].clone()
    }

    /// Completes once no file is made any more.
    async fn nothing_is_made(&self) {
        let all = u32::try_from(self.exports.limits.at_a_time).unwrap();
        let all = self.exports.at_a_time.acquire_many(all);
        let free = tokio::time::timeout(Duration::from_secs(10), all).await;
        assert!(free.expect("the threads end").is_ok());
    }

    /// Completes once a file is made.
    async fn something_is_made(&self) {
        while self.exports.at_a_time.available_permits() == self.exports.limits.at_a_time {
            tokio::task::yield_now().await;
        }
    }

    /// The file `token` names.
    fn file(&self, token: &Value) -> Option<String> {
        let file = self.exports.held.find(token.as_str().unwrap())?;
        Some(String::from_utf8(file.bytes.to_vec()).unwrap())
    }

    /// Completes once no file is held.
    async fn nothing_is_held(&self) {
        let forgotten = async {
            while self.exports.held.count() > 0 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        let forgotten = tokio::time::timeout(Duration::from_secs(10), forgotten).await;
        forgotten.expect("it is forgotten");
    }
}

/// Must not break: E18.10. The key risk of an export that loses something: Ana isn't told, or only once the file is saved. And of
/// the formats to come: a format of another app, one entry of the list, is exported as Word is.
#[tokio::test]
async fn must_not_break_what_a_file_cant_hold_is_told_before_there_is_a_file_to_save() {
    let mut talk = Talk::reads("losses", "Hello", as_the_program()).await;
    talk.exports(3).await;
    let told = talk.answer(3).await["result"].clone();
    let token = &told["export"];
    assert_eq!(
        told,
        json!({
            "export": token, "format": "odt", "size": "slides\nHello\n".len(),
            "losses": [
                {"kind": "comment", "effect": "gone", "count": 2, "details": ["Really?"]},
                {"kind": "table", "effect": "changed", "count": 1, "details": []},
            ],
        })
    );
    assert_eq!(token.as_str().unwrap().len(), 32);
    for _again in 0..2 {
        assert_eq!(talk.file(token).as_deref(), Some("slides\nHello\n"));
    }
}

/// "Ana cancels", also with "Other format…": then she asks for another.
#[tokio::test]
async fn a_file_is_forgotten_once_she_cancels_or_asks_for_another() {
    let mut talk = Talk::reads("cancel", "Hello", as_the_program()).await;
    talk.exports(3).await;
    let first = talk.answer(3).await["result"]["export"].clone();
    talk.asks(4, "cancel_export", json!({})).await;
    assert_eq!(talk.answer(4).await["result"], json!({}));
    assert_eq!((talk.file(&first), talk.exports.held.count()), (None, 0));
    // Once more, with nothing to give up.
    talk.asks(5, "cancel_export", json!({})).await;
    assert_eq!(talk.answer(5).await["result"], json!({}));
    talk.exports(6).await;
    let second = talk.answer(6).await["result"]["export"].clone();
    talk.exports(7).await;
    let third = talk.answer(7).await["result"]["export"].clone();
    assert_eq!((talk.file(&second), talk.exports.held.count()), (None, 1));
    assert!(talk.file(&third).is_some());
}

/// Must not break: E18.10. The key risk of holding files: one outlives the window it was made for, which was closed or crashed.
#[tokio::test]
async fn must_not_break_a_file_is_forgotten_with_its_window() {
    let mut talk = Talk::reads("closed", "Hello", as_the_program()).await;
    let mut other = hello(&talk.served.address, &talk.id, json!({})).await;
    frame(&mut other).await;
    send(
        &mut other,
        json!({"id": 3, "method": "export_office", "params": {"format": "odt"}}),
    )
    .await;
    while frame(&mut other).await["id"] != json!(3) {}
    talk.exports(3).await;
    let kept = talk.answer(3).await["result"]["export"].clone();
    assert_eq!(talk.exports.held.count(), 2, "each window has one of its own");
    // No goodbye: the connection ends, as in a crash.
    drop(other);
    let forgotten = async {
        while talk.exports.held.count() > 1 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), forgotten).await.unwrap();
    assert!(talk.file(&kept).is_some(), "the other window's stays");
}

/// Must not break: E18.10. "A very long text": the key risk of an export that takes long is that Ana can't type meanwhile, or that
/// it goes on for ever once nobody waits for it.
#[tokio::test]
async fn must_not_break_she_types_on_while_a_file_is_made_and_one_given_up_stops() {
    let mut talk = Talk::reads("typing", "without end", as_the_program()).await;
    talk.exports(3).await;
    talk.something_is_made().await;
    // Answered while the export before it is not.
    talk.types(4, "Not ").await;
    // Another export gives this one up, and one more waits for nobody: two are made at a time.
    talk.exports(5).await;
    assert_eq!(talk.refusal(3).await, json!("export_cancelled"));
    assert_eq!(
        talk.answer(5).await["result"]["size"],
        json!("slides\nNot without end\n".len())
    );
    talk.nothing_is_made().await;
}

#[tokio::test]
async fn a_file_that_is_made_stops_with_cancel_and_with_its_window() {
    let mut talk = Talk::reads("stops", "without end", as_the_program()).await;
    talk.exports(3).await;
    talk.something_is_made().await;
    talk.asks(4, "cancel_export", json!({})).await;
    assert_eq!(talk.refusal(3).await, json!("export_cancelled"));
    assert_eq!(talk.answer(4).await["ok"], true);
    talk.nothing_is_made().await;
    talk.exports(5).await;
    talk.something_is_made().await;
    let mut window = hello(&talk.served.address, &talk.id, json!({})).await;
    std::mem::swap(&mut window, &mut talk.window);
    drop(window);
    talk.nothing_is_made().await;
}

/// The files of two windows are made at a time; a third waits, and goes when it is given up.
#[tokio::test]
async fn more_than_two_wait_for_their_turn() {
    let mut talk = Talk::reads("turns", "without end", as_the_program()).await;
    let both = Arc::clone(&talk.exports.at_a_time).acquire_many_owned(2).await.unwrap();
    talk.exports(3).await;
    talk.asks(4, "ping", json!({})).await;
    assert_eq!(talk.answer(4).await["ok"], true, "the export waits, and nothing else");
    talk.asks(5, "cancel_export", json!({})).await;
    assert_eq!(talk.refusal(3).await, json!("export_cancelled"));
    assert_eq!(talk.answer(5).await["ok"], true);
    drop(both);
    assert_eq!(talk.exports.at_a_time.available_permits(), 2);
    assert_eq!(ExportLimits::default().at_a_time, 2);
}

/// "The file can't be made": she can try again.
#[tokio::test]
async fn an_export_that_goes_wrong_or_takes_too_long_is_refused_and_can_be_tried_again() {
    let limits = ExportLimits {
        make_for: Duration::from_millis(20),
        ..ExportLimits::default()
    };
    let mut talk = Talk::reads("late", "without end", limits).await;
    for id in [3, 4] {
        talk.exports(id).await;
        assert_eq!(talk.refusal(id).await, json!("export_failed"));
    }
    talk.nothing_is_made().await;
    assert_eq!(talk.exports.held.count(), 0);
}

#[tokio::test]
async fn what_this_build_does_not_export_is_refused() {
    let mut talk = Talk::reads("formats", "Hello", as_the_program()).await;
    for (id, format, code) in [(3, "docx", "not_in_this_build"), (4, "pdf", "bad_request")] {
        talk.asks(id, "export_office", json!({"format": format})).await;
        assert_eq!(talk.refusal(id).await, json!(code), "{format}");
    }
}

/// A file is held for half an hour, and the newest eight.
#[tokio::test]
async fn a_file_is_forgotten_after_a_while_and_when_there_are_too_many() {
    let limits = ExportLimits {
        held_for: Duration::from_millis(50),
        ..as_the_program()
    };
    let mut talk = Talk::reads("expires", "Hello", limits).await;
    talk.exports(3).await;
    assert_eq!(talk.answer(3).await["ok"], true);
    talk.nothing_is_held().await;
    let program = ExportLimits::default();
    assert_eq!((program.held, program.held_for), (8, Duration::from_mins(30)));

    let limits = ExportLimits {
        held: 1,
        ..as_the_program()
    };
    let mut talk = Talk::reads("many", "Hello", limits).await;
    talk.exports(3).await;
    let first = talk.answer(3).await["result"]["export"].clone();
    let mut other = hello(&talk.served.address, &talk.id, json!({})).await;
    send(
        &mut other,
        json!({"id": 3, "method": "export_office", "params": {"format": "odt"}}),
    )
    .await;
    while frame(&mut other).await["id"] != json!(3) {}
    assert_eq!((talk.file(&first), talk.exports.held.count()), (None, 1));
}

#[tokio::test]
async fn nothing_is_held_once_the_program_stops() {
    let mut talk = Talk::reads("program-stops", "Hello", as_the_program()).await;
    talk.exports(3).await;
    assert_eq!(talk.answer(3).await["ok"], true);
    talk.served.stop.send_replace(true);
    assert_eq!(until_closed(&mut talk.window).await.1, 1001);
    talk.nothing_is_held().await;
}

/// Must not break: E18.10. The key risk of the logs: they hold what the document is called, its words, what is lost, or what gives
/// the file out.
#[tokio::test]
async fn must_not_break_nothing_of_an_export_is_logged() {
    let logged = Logged::from_now_on();
    let mut talk = Talk::reads("logs", "Hello", as_the_program()).await;
    talk.exports(3).await;
    let token = talk.answer(3).await["result"]["export"].clone();
    let shown = format!("{:?}", talk.exports);
    let mut failing = Talk::reads("logs-panic", "a mistake", as_the_program()).await;
    failing.exports(3).await;
    assert_eq!(failing.refusal(3).await, json!("export_failed"));
    let lines = logged.lines();
    assert!(
        lines
            .iter()
            .any(|line| line.contains("writing a file for export panicked")),
        "{lines:?}"
    );
    for secret in [
        "Hello",
        "a mistake",
        "secret words",
        "Secret plan",
        "Really?",
        token.as_str().unwrap(),
    ] {
        assert!(
            !lines.iter().any(|line| line.contains(secret)) && !shown.contains(secret),
            "{secret} in {lines:?} {shown}"
        );
    }
}

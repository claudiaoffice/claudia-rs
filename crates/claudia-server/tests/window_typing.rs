//! A window types through its document host's task (Taiga #1044): its edit is answered after its events, a `look` out
//! of its session ends it, and a window that closes ends its session at once (D3120).

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod common;

use claudia_core::replication::{
    AllowAll, AuthorId, Dot, Key, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica,
};
use claudia_document_file::JsonLinesStore;
use claudia_server::documents::Documents;
use claudia_server::host::{EditRefusal, ProvisionalId, RequestToken, TextEdit, WindowCharId, WindowEvent};
use claudia_server::program::{DataFolder, DocumentId};
use common::Scratch;

/// The document "letter": named by its creating step, the first of opening 9 (D3110).
const LETTER: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x9),
    counter: 1,
});

/// The documents of a data folder holding "letter", which reads "Hi", and the id of its "i"; sessions idle for an hour.
fn documents(scratch: &Scratch) -> (Documents, WindowCharId) {
    let folder = scratch.path().join("documents").join(LETTER.to_string());
    let store = JsonLinesStore::open(folder.join("document.jsonl"), folder.join("session")).unwrap();
    let mut replica = Replica::open(OpeningId::from_random(9), store, &AllowAll).unwrap();
    let insert = |after, text: &str| {
        Primitives(vec![Primitive::Insert {
            sequence: Key::of_document("text"),
            after,
            text: text.to_owned(),
        }])
    };
    let created = replica
        .create(AuthorId(9), 0, insert(None, &PARAGRAPH_BREAK.to_string()), &AllowAll)
        .unwrap()
        .id;
    assert_eq!(DocumentId::of_creating_step(created), LETTER);
    let hi = replica
        .make(AuthorId(9), 0, insert(Some(created), "Hi"), &AllowAll)
        .unwrap()
        .id;
    let i = claudia_core::replication::Dot {
        counter: hi.counter + 1,
        ..hi
    };
    drop(replica);
    // The task runs on the wall clock: an hour of idle time keeps it from ending a session in a test.
    std::fs::write(
        scratch.path().join("settings.toml"),
        "format = 1\n[locks]\nidle = 3600\nlongest = 3600\n",
    )
    .unwrap();
    (
        Documents::new(DataFolder::lock(scratch.path()).unwrap()),
        WindowCharId::Real(i),
    )
}

async fn text(documents: &Documents) -> String {
    let fingerprint = documents.debug_fingerprint(LETTER).await.unwrap();
    fingerprint.texts[0].text.replace(PARAGRAPH_BREAK, "")
}

#[tokio::test]
async fn a_window_types_and_its_session_ends_when_it_closes() {
    let scratch = Scratch::new("window-typing-closes");
    let (documents, i) = documents(&scratch);
    let window = documents.attach_window(LETTER).await.unwrap();
    let edit = TextEdit {
        after: Some(i),
        remove: None,
        text: "!".to_owned(),
    };
    let caret = window
        .replace_text(RequestToken("1".to_owned()), edit)
        .await
        .unwrap()
        .caret;
    assert_eq!(
        caret,
        Some(WindowCharId::Provisional(ProvisionalId { session: 1, local: 1 }))
    );
    assert_eq!(text(&documents).await, "Hi", "the session is live");
    drop(window);
    assert_eq!(text(&documents).await, "Hi!", "closing the window ended it");
    documents.stop().await;
}

#[tokio::test]
async fn a_look_out_of_the_session_ends_it_and_the_window_is_told_the_names() {
    let scratch = Scratch::new("window-typing-look");
    let (documents, i) = documents(&scratch);
    let mut window = documents.attach_window(LETTER).await.unwrap();
    let edit = TextEdit {
        after: Some(i),
        remove: None,
        text: "!".to_owned(),
    };
    window.replace_text(RequestToken("1".to_owned()), edit).await.unwrap();
    assert_eq!(text(&documents).await, "Hi", "the session is live");
    window.look(None);
    // Served after the look, on the same channel; the idle time, an hour here, cannot have ended the session.
    assert_eq!(text(&documents).await, "Hi!", "the look ended it");
    assert!(matches!(
        window.next_event().await,
        Some(WindowEvent::Text { cause: Some(_), .. })
    ));
    assert!(matches!(
        window.next_event().await,
        Some(WindowEvent::Named { session: 1, .. })
    ));
    documents.stop().await;
    let edit = TextEdit {
        after: Some(i),
        remove: None,
        text: "?".to_owned(),
    };
    assert_eq!(
        window.replace_text(RequestToken("1".to_owned()), edit).await,
        Err(EditRefusal::DocumentClosing)
    );
}

#[tokio::test]
async fn the_text_shown_now_ends_the_windows_session_and_names_real_ids_only() {
    let scratch = Scratch::new("window-typing-shown-text");
    let (documents, i) = documents(&scratch);
    let mut window = documents.attach_window(LETTER).await.unwrap();
    let edit = TextEdit {
        after: Some(i),
        remove: None,
        text: "!".to_owned(),
    };
    window.replace_text(RequestToken("1".to_owned()), edit).await.unwrap();
    let shown = window.shown_text().await.unwrap();
    let texts: Vec<_> = shown.paragraphs[0]
        .chunks
        .iter()
        .map(|chunk| chunk.text.as_str())
        .collect();
    assert_eq!(texts.concat(), "Hi!");
    assert!(
        shown.paragraphs[0]
            .chunks
            .iter()
            .all(|chunk| matches!(chunk.first, WindowCharId::Real(_)))
    );
    assert!(matches!(window.next_event().await, Some(WindowEvent::Text { .. })));
    assert!(matches!(
        window.next_event().await,
        Some(WindowEvent::Named { session: 1, .. })
    ));
    documents.stop().await;
    assert_eq!(window.shown_text().await, None, "the document host has ended");
}

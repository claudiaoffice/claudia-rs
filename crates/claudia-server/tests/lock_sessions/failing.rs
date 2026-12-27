//! A lock session whose write fails: the document closes as after any failed write (D3093), whatever wrote it, a
//! keystroke, a timer, Ctrl-Z, a claim another device won, going apart or closing.
#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, DotRange, LockKind, OpeningId, Primitive, Primitives, Replica,
};
use claudia_core::storage::SealedStep;
use claudia_server::host::{DocumentHost, EditRefusal, HostNow, MadeHere, TextEdit, WindowCharId, WindowId};
use claudia_server::program::Settings;

use super::device::{text_key, token};
use crate::common::Scratch;
use crate::failing_store::{FailingStore, Then};

/// Carl's opening: the peer that made the document.
pub(super) const CARL: OpeningId = OpeningId::from_random(77);

/// Carl's replica of "brown fox", which he made in two steps: the creating step, then the text.
pub(super) fn carl() -> (Replica, Dot) {
    let mut carl = Replica::new(CARL);
    carl.create(AuthorId(7), 0, Primitives::default(), &AllowAll).unwrap();
    let typed = Primitives(vec![Primitive::Insert {
        sequence: text_key(),
        after: None,
        text: "brown fox".to_owned(),
    }]);
    let text = carl.make(AuthorId(7), 0, typed, &AllowAll).unwrap().id;
    (carl, text)
}

/// The `index`th character of "brown fox", for a window.
pub(super) fn character(text: Dot, index: u64) -> WindowCharId {
    WindowCharId::Real(Dot {
        counter: text.counter + index,
        ..text
    })
}

/// Ana's document host over `store`, which holds Carl's two steps; idle 2 s and longest 3 s; and the dot of the text.
pub(super) fn ana(scratch: &Scratch, store: FailingStore) -> (DocumentHost<FailingStore>, Replica, Dot) {
    let data = scratch.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(
        data.join("settings.toml"),
        "format = 1\n[locks]\nidle = 2\nlongest = 3\n",
    )
    .unwrap();
    let folder = super::device::document_folder(scratch.path()).unwrap();
    let settings = Settings::load(&data).unwrap();
    let (mut host, _) =
        crate::signed_in::open_host("Ana", folder, &settings, HostNow { wall_seconds: 0 }, |_| Ok(store)).unwrap();
    let (carl, text) = carl();
    for step in carl.history().steps() {
        let _ = host.receive(None, &SealedStep::seal(step), HostNow { wall_seconds: 0 });
    }
    (host, carl, text)
}

/// A store whose step appends never fail, its other writes as `set` says.
fn failing(set: impl FnOnce(&mut FailingStore)) -> FailingStore {
    let mut store = FailingStore::default();
    set(&mut store);
    store
}

pub(super) fn at(wall_seconds: u64) -> HostNow {
    HostNow { wall_seconds }
}

/// `text` typed after `after`.
pub(super) fn typing(after: Option<WindowCharId>, text: &str) -> TextEdit {
    TextEdit {
        after,
        remove: None,
        text: text.to_owned(),
    }
}

/// Whether the document host refuses another letter of `window` with the document closing.
fn closing(host: &mut DocumentHost<FailingStore>, window: WindowId) -> bool {
    let (refused, _) = host.replace_text(window, token(), typing(None, "x"), at(50));
    refused == Err(EditRefusal::DocumentClosing)
}

/// Closing ends the live session, whose result is a write: when it fails, the document closes as after any failed
/// write (D3093), and the opening stays on the list.
#[test]
fn a_close_whose_session_result_cannot_be_written_says_the_store_failed() {
    let scratch = Scratch::new("failed-close-session");
    let (mut host, _, text) = ana(&scratch, FailingStore::after(2, Then::Fail));
    let listed = || {
        let folder = super::device::document_folder(scratch.path()).unwrap();
        folder.not_closed_cleanly()
    };
    let opening = listed();
    let window = host.attach(at(0)).unwrap().0.window;
    assert!(
        host.replace_text(window, token(), typing(Some(character(text, 8)), "!"), at(0))
            .0
            .is_ok(),
        "the session is saved, not appended"
    );
    assert!(host.close(at(0)).store_failed, "the result could not be appended");
    assert_eq!(listed(), opening);
}

/// Another window takes the lock over, and the session it ends cannot be written: the edit is answered at once with
/// the document closing (D3093), and nothing more is made.
#[test]
fn a_take_over_whose_ending_cannot_be_written_closes_the_document_at_once() {
    let scratch = Scratch::new("failed-take-over");
    let (mut host, _, text) = ana(&scratch, FailingStore::after(2, Then::Fail));
    let (first, second) = (
        host.attach(at(0)).unwrap().0.window,
        host.attach(at(0)).unwrap().0.window,
    );
    assert!(
        host.replace_text(first, token(), typing(Some(character(text, 8)), "!"), at(0))
            .0
            .is_ok()
    );
    let (refused, output) = host.replace_text(second, token(), typing(None, "?"), at(0));
    assert_eq!(refused, Err(EditRefusal::DocumentClosing));
    assert!(host.store_failed());
    let claimed = output
        .made
        .iter()
        .any(|made| matches!(made, MadeHere::Lock(entry) if matches!(entry.kind, LockKind::Claim { .. })));
    assert!(!claimed, "no new claim: {output:?}");
    assert!(closing(&mut host, first), "nothing more is taken in");
}

/// The session hand-over at the longest time makes the result first; when the new claim after it cannot be written,
/// the result made is handed out all the same, and the document closes.
#[test]
fn a_session_hand_over_whose_new_claim_cannot_be_written_hands_out_the_result_and_closes_the_document() {
    let scratch = Scratch::new("failed-hand-over");
    let (mut host, _, text) = ana(&scratch, failing(|store| store.locks_from = Some(1)));
    let window = host.attach(at(0)).unwrap().0.window;
    let caret = host
        .replace_text(window, token(), typing(Some(character(text, 8)), "s"), at(0))
        .0
        .unwrap()
        .caret;
    let caret = host
        .replace_text(window, token(), typing(caret, "!"), at(1))
        .0
        .unwrap()
        .caret;
    assert!(host.replace_text(window, token(), typing(caret, "!"), at(2)).0.is_ok());
    assert_eq!(
        host.deadline(),
        Some(at(3)),
        "the longest time comes before the idle time"
    );
    let output = host.tick(at(3));
    assert!(host.store_failed());
    assert!(
        output.made.iter().any(|made| matches!(made, MadeHere::Step(_))),
        "the result is handed out: {output:?}"
    );
    assert!(closing(&mut host, window));
}

/// The saves a first keystroke makes: the session as it begins, then with the keystroke.
const SAVES: usize = 2;

/// Ctrl-Z in the live session saves it as typing does: when the save fails, the document closes.
#[test]
fn a_ctrl_z_whose_session_cannot_be_saved_closes_the_document() {
    let scratch = Scratch::new("failed-undo");
    let (mut host, _, text) = ana(&scratch, failing(|store| store.saves_from = Some(SAVES)));
    let window = host.attach(at(0)).unwrap().0.window;
    assert!(
        host.replace_text(window, token(), typing(Some(character(text, 8)), "s"), at(0))
            .0
            .is_ok()
    );
    assert!(!host.store_failed(), "the keystroke was saved");
    let _ = host.undo(window, at(0));
    assert!(host.store_failed());
    assert!(closing(&mut host, window));
}

/// A claim another device won ends the live session at once; when its result cannot be written, the document closes.
#[test]
fn a_lost_claim_whose_ending_cannot_be_written_closes_the_document() {
    let scratch = Scratch::new("failed-lost");
    let (mut host, mut carl, text) = ana(&scratch, FailingStore::after(3, Then::Fail));
    let window = host.attach(at(0)).unwrap().0.window;
    // A first session and its release, so that Ana's next claim comes after Carl's, which then wins (D3062).
    assert!(
        host.replace_text(window, token(), typing(Some(character(text, 8)), "s"), at(0))
            .0
            .is_ok()
    );
    let _ = host.tick(at(2));
    assert!(
        host.deadline().is_none() && !host.store_failed(),
        "the first session ended"
    );
    let brown = DotRange {
        opening: CARL,
        first: text.counter,
        last: text.counter + 4,
    };
    let carls = carl.claim(AuthorId(7), 3, &Branch::Main, vec![brown]).unwrap().clone();
    assert!(
        host.replace_text(window, token(), typing(Some(character(text, 4)), " red"), at(3))
            .0
            .is_ok()
    );
    let _ = host.receive_lock(&carls, at(3));
    assert!(host.store_failed());
    assert!(closing(&mut host, window));
}

/// Going apart ends the live session on the offline branch; when its result cannot be written, the document closes.
#[test]
fn going_apart_with_a_session_whose_ending_cannot_be_written_closes_the_document() {
    let scratch = Scratch::new("failed-apart");
    let (mut host, _, text) = ana(&scratch, FailingStore::after(2, Then::Fail));
    let window = host.attach(at(0)).unwrap().0.window;
    assert!(
        host.replace_text(window, token(), typing(Some(character(text, 8)), "s"), at(0))
            .0
            .is_ok()
    );
    let _ = host.device_apart(at(1));
    assert!(host.store_failed());
    assert!(closing(&mut host, window));
}

/// A lock entry from another device that cannot be stored closes the document, as any failed write does.
#[test]
fn a_lock_entry_from_another_device_that_cannot_be_stored_closes_the_document() {
    let scratch = Scratch::new("failed-lock-entry");
    let (mut host, mut carl, text) = ana(&scratch, failing(|store| store.locks_from = Some(0)));
    let fox = DotRange {
        opening: CARL,
        first: text.counter + 6,
        last: text.counter + 8,
    };
    let carls = carl.claim(AuthorId(7), 0, &Branch::Main, vec![fox]).unwrap().clone();
    let _ = host.receive_lock(&carls, at(0));
    assert!(host.store_failed());
}

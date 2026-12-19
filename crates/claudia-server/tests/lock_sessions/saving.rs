//! The session is saved as it goes, before each edit is answered (D3120, the scenarios' Q19), so a kill keeps every
//! letter answered; a session never outlives its window; a clean close ends the session and its claim.

use claudia_core::replication::LockKind;
use claudia_server::host::{MadeHere, TextEdit, WindowCharId, WindowId};
use proptest::prelude::*;

use super::device::Device;

const DOG: &str = "The quick brown fox jumps over the lazy dog";

/// Must not break: E18.2. The key risk of lock sessions in the document host: a letter the window was answered for is
/// lost when the device is killed, as the session was not saved before the answer. Ana types a letter a second, across
/// the idle time and a session hand-over at the longest time, and her device is killed after each answer; the next opening
/// recovers every letter.
#[test]
fn must_not_break_every_letter_answered_survives_a_kill() {
    let letters = "abcdefghijklmnopqrst";
    for kill_after in 1..=letters.len() {
        let mut ana = Device::new(&format!("kill-{kill_after}"), &[DOG]);
        let window = ana.attach();
        let mut caret = Some(ana.after("dog"));
        for (second, letter) in (100..).zip(letters.chars()).take(kill_after) {
            // A pause past the idle time after the fourth letter.
            let second = if second > 103 { second + 3 } else { second };
            // An ended session's provisional ids still resolve at the door, so the caret is sent as it is.
            ana.tick(second);
            caret = ana.type_after(window, caret, &letter.to_string());
        }
        ana.kill();
        assert_eq!(ana.recovered_text(), format!("{DOG}{}", &letters[..kill_after]));
    }
}

#[test]
fn a_clean_close_ends_the_session_and_closes_cleanly() {
    let mut ana = Device::new("close", &[DOG]);
    let window = ana.attach();
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    let made: Vec<_> = ana
        .close()
        .into_iter()
        .filter_map(|event| match event {
            super::device::Event::Made(made) => Some(made),
            super::device::Event::Window(..) => None,
        })
        .collect();
    assert!(
        matches!(made.as_slice(), [MadeHere::Step(_), MadeHere::Lock(release)] if matches!(release.kind, LockKind::Release { .. })),
        "closing hands out the session's result and its release, for the connections: {made:?}"
    );
    assert!(ana.not_closed_cleanly().is_empty(), "every claim was released");
    assert_eq!(ana.recovered_text(), "The quick brown red fox jumps over the lazy dog");
}

/// One thing a window of Ana's does.
#[derive(Debug, Clone)]
enum Action {
    /// Window `window` replaces up to `length` characters from `at` with `text`.
    Edit {
        window: usize,
        at: usize,
        length: usize,
        text: String,
    },
    /// The clock moves on by `seconds`.
    Wait { seconds: u64 },
    /// Window `window` moves its caret to `at`.
    Look { window: usize, at: usize },
    /// Window `window` closes, and opens again.
    Reopen { window: usize },
    /// Ctrl-Z in window `window`.
    Undo { window: usize },
}

fn action() -> impl Strategy<Value = Action> {
    prop_oneof![
        6 => (0..2_usize, 0..60_usize, 0..3_usize, "[a-z ]{0,3}")
            .prop_map(|(window, at, length, text)| Action::Edit { window, at, length, text }),
        2 => (0..12_u64).prop_map(|seconds| Action::Wait { seconds }),
        1 => (0..2_usize, 0..60_usize).prop_map(|(window, at)| Action::Look { window, at }),
        1 => (0..2_usize).prop_map(|window| Action::Reopen { window }),
        1 => (0..2_usize).prop_map(|window| Action::Undo { window }),
    ]
}

/// Plays `actions` on Ana's device with two windows, reading places from Ben's text, which holds what her device made
/// so far; after each, a session never outlives the window that typed last.
fn play(ana: &mut Device, actions: &[Action]) {
    let mut windows = [ana.attach(), ana.attach()];
    let mut typing: Option<WindowId> = None;
    for action in actions {
        match action {
            Action::Edit {
                window,
                at,
                length,
                text,
            } => {
                let edit = ana.edit_at(*at, *length, text);
                if ana.edit(windows[*window], edit).0.is_ok() {
                    typing = Some(windows[*window]);
                }
            }
            Action::Wait { seconds } => {
                let now = ana.now + seconds;
                ana.tick(now);
            }
            Action::Look { window, at } => {
                let at = ana.edit_at(*at, 0, "").after;
                ana.look(windows[*window], at);
            }
            Action::Reopen { window } => {
                ana.detach(windows[*window]);
                if typing == Some(windows[*window]) {
                    assert_eq!(ana.deadline(), None, "the session ended with its window");
                }
                windows[*window] = ana.attach();
            }
            Action::Undo { window } => {
                ana.undo(windows[*window]);
            }
        }
    }
}

impl Device {
    /// The edit that replaces up to `length` characters from `at` of Ben's text with `text`, named by real ids.
    fn edit_at(&self, at: usize, length: usize, text: &str) -> TextEdit {
        let characters = self.ben.content().text(&super::device::text_key());
        let id = |position: usize| characters.and_then(|text| text.id_at(position)).map(WindowCharId::Real);
        let shown = characters.map_or(0, claudia_core::replication::Sequence::len);
        // The first paragraph break stays: typing goes after it.
        let at = 1 + at % shown.max(1);
        let length = length.min(shown.saturating_sub(at));
        TextEdit {
            after: id(at - 1),
            remove: (length > 0)
                .then(|| (id(at), id(at + length - 1)))
                .and_then(|(first, last)| first.zip(last)),
            text: text.to_owned(),
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Whatever two windows do, a kill keeps what a clean close keeps: the saved session always matches what was
    /// typed.
    #[test]
    fn a_kill_keeps_what_a_clean_close_keeps(actions in proptest::collection::vec(action(), 1..30)) {
        let mut killed = Device::new("property-killed", &[DOG, "Far away"]);
        play(&mut killed, &actions);
        killed.kill();
        let mut closed = Device::new("property-closed", &[DOG, "Far away"]);
        play(&mut closed, &actions);
        closed.close();
        prop_assert_eq!(killed.recovered_text(), closed.recovered_text());
    }
}

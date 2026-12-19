//! A session begins at a window's first keystroke and ends at the idle time; at the longest time it is handed over,
//! claiming before it releases, so that others see no gap (D3028, D3120).

use claudia_core::replication::LockKind;
use claudia_server::host::{ProvisionalId, ProvisionalName, WindowCharId, WindowEvent};

use super::device::{Device, locks, told};

const DOG: &str = "The quick brown fox jumps over the lazy dog";

fn provisional(session: u64, local: u64) -> WindowCharId {
    WindowCharId::Provisional(ProvisionalId { session, local })
}

#[test]
fn a_keystroke_begins_a_session_named_by_provisional_ids_and_nothing_reaches_the_history() {
    let mut ana = Device::new("begins", &[DOG]);
    let window = ana.attach();
    assert_eq!(ana.deadline(), None, "no session, no time to wait for");
    let brown = ana.after("brown");
    let caret = ana.type_after(window, Some(brown), " ");
    assert_eq!(caret, Some(provisional(1, 1)));
    let caret = ana.type_after(window, caret, "red");
    assert_eq!(caret, Some(provisional(1, 4)), "typed into the same session");
    assert_eq!(ana.ben_text(), DOG, "nothing in the history yet");
    assert_eq!(ana.ben_claims().len(), 1, "Ben holds Ana's claim");
    assert_eq!(ana.deadline(), Some(102), "the idle time after the last keystroke");
}

#[test]
fn a_session_ends_at_the_idle_time_with_its_result_then_its_release() {
    let mut ana = Device::new("idle", &[DOG]);
    let window = ana.attach();
    let brown = ana.after("brown");
    let caret = ana.type_after(window, Some(brown), " ");
    ana.now = 101;
    ana.type_after(window, caret, "red");
    assert!(ana.tick(102).is_empty(), "not idle yet");
    let events = ana.tick(103);
    assert_eq!(ana.ben_text(), "The quick brown red fox jumps over the lazy dog");
    let red = ana.after("brown red");
    let WindowCharId::Real(last) = red else {
        panic!("a real id");
    };
    let first = claudia_core::replication::Dot {
        counter: last.counter - 3,
        ..last
    };
    assert_eq!(
        told(&events, window),
        [WindowEvent::Named {
            session: 1,
            names: vec![ProvisionalName {
                from: 1,
                to: first,
                count: 4
            }],
        }]
    );
    assert!(matches!(locks(&events).as_slice(), [release] if matches!(release.kind, LockKind::Release { .. })));
    assert_eq!(ana.ben_claims(), []);
    assert_eq!(ana.deadline(), None);
    let caret = ana.type_after(window, Some(provisional(1, 4)), "!");
    assert_eq!(
        caret,
        Some(provisional(2, 1)),
        "an ended session's id resolves, and a new session begins"
    );
}

/// Ana types on without a pause past the longest time; Ben, who takes in what her device makes in order, holds her
/// claim the whole time, and every letter is in the text once, in order.
#[test]
fn typing_on_past_the_longest_time_hands_the_session_over_without_a_gap() {
    let mut ana = Device::new("longest", &[DOG]);
    let window = ana.attach();
    let mut caret = Some(ana.after("dog"));
    let mut typed = String::new();
    for second in 100..125 {
        let events = ana.tick(second);
        if let [WindowEvent::Named { session, names }] = told(&events, window).as_slice() {
            // The window renames its caret, as it does every id it holds.
            let Some(WindowCharId::Provisional(ProvisionalId { local, .. })) = caret else {
                panic!("the caret was typed in the session");
            };
            let name = names
                .iter()
                .find(|name| name.from <= local && local < name.from + name.count);
            let name = name.expect("the caret's character is named");
            caret = Some(WindowCharId::Real(claudia_core::replication::Dot {
                counter: name.to.counter + local - name.from,
                ..name.to
            }));
            assert_eq!(*session, if second < 115 { 1 } else { 2 });
        }
        if second > 100 {
            assert_eq!(
                ana.ben_claims().len(),
                1,
                "Ben sees Ana's words held at second {second}"
            );
        }
        let letter = char::from(b'a' + u8::try_from(second % 26).unwrap_or(0)).to_string();
        caret = ana.type_after(window, caret, &letter);
        typed.push_str(&letter);
    }
    ana.tick(200);
    assert_eq!(ana.ben_text(), format!("{DOG}{typed}"));
    assert_eq!(ana.ben_claims(), []);
}

#[test]
fn a_session_hand_over_claims_the_new_words_before_it_releases_the_old() {
    let mut ana = Device::new("session hand-over-order", &[DOG]);
    let window = ana.attach();
    let dog = ana.after("dog");
    let mut caret = ana.type_after(window, Some(dog), "s");
    let old = ana.ben_claims();
    for second in 101..110 {
        ana.now = second;
        caret = ana.type_after(window, caret, "s");
    }
    let events = ana.tick(110);
    let [claim, release] = locks(&events).try_into().expect("a claim and a release");
    assert!(matches!(claim.kind, LockKind::Claim { .. }));
    assert_eq!(release.kind, LockKind::Release { claim: old[0] });
    assert_eq!(ana.ben_claims(), [claim.id]);
    assert_eq!(ana.deadline(), Some(112), "the new session's idle time");
}

/// Edits that come without a pause may starve the document host's timer: an edit at the idle deadline, with no tick
/// before it, finds the session over, ends it first, and begins a new one.
#[test]
fn an_edit_at_the_deadline_without_a_tick_ends_the_session_first() {
    let mut ana = Device::new("deadline-edit", &[DOG]);
    let window = ana.attach();
    let brown = ana.after("brown");
    let caret = ana.type_after(window, Some(brown), " red");
    ana.now = 102;
    let edit = claudia_server::host::TextEdit {
        after: caret,
        remove: None,
        text: "!".to_owned(),
    };
    let (done, events) = ana.edit(window, edit);
    assert!(matches!(
        told(&events, window).as_slice(),
        [WindowEvent::Named { session: 1, .. }]
    ));
    assert_eq!(
        done.map(|done| done.caret),
        Ok(Some(provisional(2, 1))),
        "a new session"
    );
}

/// The same for a `look` and a Ctrl-Z: the session past its deadline ends before either is taken in.
#[test]
fn a_look_or_an_undo_at_the_deadline_without_a_tick_ends_the_session_first() {
    for undo in [false, true] {
        let mut ana = Device::new(&format!("deadline-look-{undo}"), &[DOG]);
        let window = ana.attach();
        let brown = ana.after("brown");
        let caret = ana.type_after(window, Some(brown), " red");
        ana.now = 102;
        let events = if undo {
            ana.undo(window)
        } else {
            ana.look(window, caret)
        };
        assert!(matches!(
            told(&events, window).as_slice(),
            [WindowEvent::Named { session: 1, .. }]
        ));
        ana.tick(200);
        assert_eq!(
            ana.ben_text(),
            "The quick brown red fox jumps over the lazy dog",
            "nothing undone"
        );
    }
}

/// Idle and longest fall on the same second: the session ends, and is not handed over.
#[test]
fn a_session_idle_at_its_longest_time_ends_without_a_hand_over() {
    let mut ana = Device::new("idle-and-longest", &[DOG]);
    let window = ana.attach();
    let dog = ana.after("dog");
    let mut caret = ana.type_after(window, Some(dog), "s");
    ana.now = 108;
    caret = ana.type_after(window, caret, "s");
    assert!(caret.is_some());
    let events = ana.tick(110);
    let kinds: Vec<_> = locks(&events).into_iter().map(|entry| entry.kind).collect();
    assert!(
        matches!(kinds.as_slice(), [LockKind::Release { .. }]),
        "a release, no new claim: {kinds:?}"
    );
    assert_eq!(ana.deadline(), None);
}

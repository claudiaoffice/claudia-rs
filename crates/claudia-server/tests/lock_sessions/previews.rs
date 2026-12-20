//! The previews (D3120, D3133): while one window types in a lock session, the device's other windows see
//! the session's text live, outside the history, and see the real text once it ends. Every test keeps each window as
//! the browser does ([`WindowMirror`]) and checks what it then draws.

use claudia_core::replication::PARAGRAPH_BREAK;
use claudia_server::host::{PreviewId, ProvisionalId, TextEdit, TypingPreview, WindowCharId, WindowEvent, WindowId};

use super::device::{Device, Event};
use super::window_mirror::WindowMirror;

const DOG: &str = "The quick brown fox jumps over the lazy dog";

fn provisional(session: u64, local: u64) -> WindowCharId {
    WindowCharId::Provisional(ProvisionalId { session, local })
}

/// Deletes from `first` to `last`, the window's caret right after `after`, as the browser sends a delete.
fn removing(after: WindowCharId, first: WindowCharId, last: WindowCharId) -> TextEdit {
    TextEdit {
        after: Some(after),
        remove: Some((first, last)),
        text: String::new(),
    }
}

/// The previews events for `window` among `events`.
fn previews(events: &[Event], window: WindowId) -> Vec<Vec<TypingPreview>> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Window(to, WindowEvent::Previews(set)) if *to == window => Some(set.clone()),
            _ => None,
        })
        .collect()
}

/// Ana's device with two windows on [`DOG`]: the one that types and the other, as the browser keeps each.
fn two_windows(test: &str) -> (Device, WindowMirror, WindowMirror) {
    let mut ana = Device::new(test, &[DOG]);
    let (typing, shown) = ana.attach_shown();
    let (other, shown_other) = ana.attach_shown();
    (
        ana,
        WindowMirror::new(typing, &shown),
        WindowMirror::new(other, &shown_other),
    )
}

/// Must not break: E18.3. The key risk of the previews (D3133): a second window of the device must see what the
/// first types live, keystroke by keystroke, and the real text, once only, when the session ends.
#[test]
fn must_not_break_another_window_sees_the_typing_live_and_the_real_text_at_the_release() {
    let (mut ana, mut typing, mut other) = two_windows("previews-live");
    let brown = ana.after("brown");
    let (_, events) = ana.edit(
        typing.window(),
        TextEdit {
            after: Some(brown),
            remove: None,
            text: " red".to_owned(),
        },
    );
    typing.apply(&events);
    other.apply(&events);
    assert_eq!(other.text(), DOG, "the history has nothing new yet");
    assert_eq!(other.drawn(), "The quick brown red fox jumps over the lazy dog");
    let [preview] = other.previews() else {
        panic!("one preview: {events:?}");
    };
    assert_eq!(preview.id, PreviewId::Session(1));
    assert_eq!(
        preview.text.chars().nth(usize::try_from(preview.caret).unwrap() - 1),
        Some('d')
    );
    assert_eq!(
        previews(&events, typing.window()),
        Vec::<Vec<TypingPreview>>::new(),
        "the typing window draws its own"
    );
    let (_, events) = ana.edit(
        typing.window(),
        TextEdit {
            after: Some(provisional(1, 4)),
            remove: None,
            text: "dish".to_owned(),
        },
    );
    other.apply(&events);
    assert_eq!(other.drawn(), "The quick brown reddish fox jumps over the lazy dog");
    // The idle time: the preview goes before the real text comes, so the window never draws both.
    let events = ana.tick(103);
    let order: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            Event::Window(to, WindowEvent::Previews(set)) if *to == other.window() && set.is_empty() => Some("gone"),
            Event::Window(to, WindowEvent::Text { .. }) if *to == other.window() => Some("text"),
            _ => None,
        })
        .collect();
    assert_eq!(order, ["gone", "text"]);
    other.apply(&events);
    assert_eq!(other.previews(), []);
    assert_eq!(other.drawn(), "The quick brown reddish fox jumps over the lazy dog");
    assert_eq!(other.text(), ana.ben_text());
}

#[test]
fn characters_typed_and_deleted_again_never_reach_another_window_once_deleted() {
    let (mut ana, mut typing, mut other) = two_windows("previews-deleted");
    let brown = ana.after("brown");
    let steps = [
        (
            TextEdit {
                after: Some(brown),
                remove: None,
                text: " zq".to_owned(),
            },
            "The quick brown zq fox jumps over the lazy dog",
        ),
        (
            removing(provisional(1, 1), provisional(1, 2), provisional(1, 3)),
            "The quick brown  fox jumps over the lazy dog",
        ),
        (
            TextEdit {
                after: Some(provisional(1, 1)),
                remove: None,
                text: "red".to_owned(),
            },
            "The quick brown red fox jumps over the lazy dog",
        ),
    ];
    for (edit, drawn) in steps {
        let (_, events) = ana.edit(typing.window(), edit);
        typing.apply(&events);
        other.apply(&events);
        assert_eq!(other.drawn(), drawn);
    }
    let events = ana.tick(103);
    let texts = other.apply(&events);
    assert!(!format!("{texts:?}").contains('z'), "{texts:?}");
    assert_eq!(other.text(), "The quick brown red fox jumps over the lazy dog");
}

#[test]
fn deleting_words_that_were_there_shows_in_the_preview_and_keeps_its_range() {
    let (mut ana, mut typing, mut other) = two_windows("previews-delete-kept");
    let brown = ana.after("brown");
    let f = ana.after("brown f");
    let fox = ana.after("brown fox");
    ana.type_after(typing.window(), Some(brown), " red");
    let (_, events) = ana.edit(typing.window(), removing(provisional(1, 4), f, fox));
    typing.apply(&events);
    other.apply(&events);
    assert_eq!(other.text(), DOG, "the history has nothing new yet");
    assert_eq!(other.drawn(), "The quick brown red  jumps over the lazy dog");
    let [preview] = other.previews() else {
        panic!("one preview: {events:?}");
    };
    assert!(
        preview.char_range.is_some(),
        "the words deleted are still held: {preview:?}"
    );
}

#[test]
fn the_caret_counts_unicode_scalar_values() {
    let (mut ana, mut typing, mut other) = two_windows("previews-caret");
    let brown = ana.after("brown");
    let (_, events) = ana.edit(
        typing.window(),
        TextEdit {
            after: Some(brown),
            remove: None,
            text: " 😀é".to_owned(),
        },
    );
    typing.apply(&events);
    other.apply(&events);
    let [preview] = other.previews() else {
        panic!("one preview: {events:?}");
    };
    let caret = usize::try_from(preview.caret).unwrap();
    let before: String = preview.text.chars().take(caret).collect();
    assert!(before.ends_with("brown 😀é"), "{before:?}");
}

#[test]
fn a_window_attached_while_a_session_lives_is_welcomed_with_its_preview() {
    let mut ana = Device::new("previews-welcome", &[DOG]);
    let typing = ana.attach();
    let brown = ana.after("brown");
    ana.type_after(typing, Some(brown), " red");
    let (late, welcome) = ana.attach_welcome();
    let mut mirror = WindowMirror::new(late, &welcome.text);
    mirror.apply(&[Event::Window(late, WindowEvent::Previews(welcome.previews.clone()))]);
    assert_eq!(mirror.drawn(), "The quick brown red fox jumps over the lazy dog");
    let events = ana.tick(103);
    assert_eq!(previews(&events, late), [Vec::new()]);
}

#[test]
fn the_preview_goes_when_the_typing_window_leaves() {
    let (mut ana, mut typing, mut other) = two_windows("previews-leave");
    let brown = ana.after("brown");
    let (_, events) = ana.edit(
        typing.window(),
        TextEdit {
            after: Some(brown),
            remove: None,
            text: " red".to_owned(),
        },
    );
    typing.apply(&events);
    other.apply(&events);
    assert_eq!(other.previews().len(), 1);
    let events = ana.detach(typing.window());
    other.apply(&events);
    assert_eq!(other.previews(), []);
    assert_eq!(other.drawn(), "The quick brown red fox jumps over the lazy dog");
}

#[test]
fn typing_at_the_head_of_an_empty_paragraph_previews_after_its_break_with_no_range() {
    let mut ana = Device::new("previews-empty", &[DOG, ""]);
    let (typing, shown) = ana.attach_shown();
    let (other, shown_other) = ana.attach_shown();
    let mut typing = WindowMirror::new(typing, &shown);
    let mut other = WindowMirror::new(other, &shown_other);
    let end = ana.after(&format!("dog{PARAGRAPH_BREAK}"));
    let (_, events) = ana.edit(
        typing.window(),
        TextEdit {
            after: Some(end),
            remove: None,
            text: "Hi".to_owned(),
        },
    );
    typing.apply(&events);
    other.apply(&events);
    let [preview] = other.previews() else {
        panic!("one preview: {events:?}");
    };
    assert_eq!(preview.char_range, None);
    assert_eq!(other.drawn(), format!("{DOG}¶Hi"));
}

/// At the longest time the session is handed over: session 1's preview goes before its result comes as real text, and
/// session 2's preview, which holds that result, comes after it, so the other window never places a preview over
/// characters it does not hold yet (D3133).
#[test]
fn at_a_hand_over_the_old_preview_goes_before_the_result_and_the_new_one_comes_after() {
    let (mut ana, mut typing, mut other) = two_windows("previews-hand-over");
    let mut caret = Some(ana.after("dog"));
    let mut typed = String::new();
    let mut handed_over = false;
    for second in 100..113 {
        let events = ana.tick(second);
        typing.apply(&events);
        other.apply(&events);
        if let Some(names) = events.iter().find_map(|event| match event {
            Event::Window(to, WindowEvent::Named { names, .. }) if *to == typing.window() => Some(names),
            _ => None,
        }) {
            let Some(WindowCharId::Provisional(ProvisionalId { local, .. })) = caret else {
                panic!("the caret was typed in the session");
            };
            let name = names
                .iter()
                .find(|name| name.from <= local && local < name.from + name.count)
                .unwrap();
            caret = Some(WindowCharId::Real(claudia_core::replication::Dot {
                counter: name.to.counter + local - name.from,
                ..name.to
            }));
            let order: Vec<String> = events
                .iter()
                .filter_map(|event| match event {
                    Event::Window(to, WindowEvent::Previews(set)) if *to == other.window() => Some(format!(
                        "{:?}",
                        set.iter().map(|preview| preview.id).collect::<Vec<_>>()
                    )),
                    Event::Window(to, WindowEvent::Text { .. }) if *to == other.window() => Some("text".to_owned()),
                    _ => None,
                })
                .collect();
            assert_eq!(order, ["[]", "text", "[Session(2)]"]);
            handed_over = true;
        }
        assert_eq!(other.drawn(), format!("{DOG}{typed}"), "at second {second}");
        let letter = char::from(b'a' + u8::try_from(second % 26).unwrap()).to_string();
        let (done, events) = ana.edit(
            typing.window(),
            TextEdit {
                after: caret,
                remove: None,
                text: letter.clone(),
            },
        );
        caret = done.unwrap().caret;
        typing.apply(&events);
        other.apply(&events);
        typed.push_str(&letter);
        assert_eq!(
            other.drawn(),
            format!("{DOG}{typed}"),
            "after typing at second {second}"
        );
    }
    assert!(handed_over);
}

/// Carl's replica, with every step Ben has and none of Ana's lock entries; and his claim on `word`, which beats a later
/// one of Ana's.
#[expect(clippy::panic, clippy::expect_used, reason = "a helper of the tests")]
fn carl_claims(ana: &Device, word: &str) -> claudia_core::replication::LockEntry {
    use claudia_core::replication::{AllowAll, AuthorId, Branch, DotRange, OpeningId, Replica};
    let mut carl = Replica::new(OpeningId::from_random(0xca11));
    for step in ana.ben.history().steps() {
        let Ok(_) = carl.receive(step.clone(), &AllowAll);
    }
    let WindowCharId::Real(last) = ana.after(word) else {
        panic!("a real id");
    };
    let length = u64::try_from(word.chars().count()).expect("a short word");
    let holds = vec![DotRange {
        opening: last.opening,
        first: last.counter + 1 - length,
        last: last.counter,
    }];
    carl.claim(AuthorId(3), ana.now, &Branch::Main, holds)
        .expect("nothing holds it at Carl's")
        .clone()
}

#[test]
fn the_preview_goes_when_the_claim_lost() {
    let (mut ana, mut typing, mut other) = two_windows("previews-lost");
    let dog = ana.after("dog");
    ana.type_after(typing.window(), Some(dog), "s");
    let events = ana.tick(110);
    typing.apply(&events);
    other.apply(&events);
    let carls = carl_claims(&ana, "brown");
    let brown = ana.after("brown");
    let (_, events) = ana.edit(
        typing.window(),
        TextEdit {
            after: Some(brown),
            remove: None,
            text: " red".to_owned(),
        },
    );
    other.apply(&events);
    assert_eq!(other.previews().len(), 1);
    let events = ana.receive_lock(&carls);
    other.apply(&events);
    assert_eq!(other.previews(), []);
    assert_eq!(other.drawn(), other.text());
}

#[test]
fn the_preview_goes_when_the_device_goes_apart() {
    let (mut ana, mut typing, mut other) = two_windows("previews-apart");
    let brown = ana.after("brown");
    let (_, events) = ana.edit(
        typing.window(),
        TextEdit {
            after: Some(brown),
            remove: None,
            text: " red".to_owned(),
        },
    );
    typing.apply(&events);
    other.apply(&events);
    assert_eq!(other.previews().len(), 1);
    let events = ana.device_apart();
    other.apply(&events);
    assert_eq!(other.previews(), []);
    assert_eq!(other.drawn(), "The quick brown red fox jumps over the lazy dog");
}

#[test]
fn closing_the_document_tells_no_window_of_its_previews() {
    let (mut ana, typing, _other) = two_windows("previews-close");
    let brown = ana.after("brown");
    ana.type_after(typing.window(), Some(brown), " red");
    let events = ana.close();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Window(_, WindowEvent::Previews(_)))),
        "{events:?}"
    );
}

#[test]
fn a_window_that_left_while_a_session_lives_is_told_nothing_when_it_ends() {
    let (mut ana, typing, other) = two_windows("previews-other-leaves");
    let brown = ana.after("brown");
    ana.type_after(typing.window(), Some(brown), " red");
    assert_eq!(ana.detach(other.window()), []);
    let events = ana.tick(103);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Window(to, _) if *to == other.window())),
        "{events:?}"
    );
}

//! The text an export takes (E18.10) is what the window draws at that moment, typing included; and taking it changes nothing.

use claudia_core::replication::PARAGRAPH_BREAK;
use claudia_exchange::ExchangeParagraph;
use claudia_server::host::{ProvisionalId, TextEdit, WindowCharId, WindowId};

use super::device::Device;
use super::window_mirror::WindowMirror;

/// The text `window` would export, `¶` between paragraphs, as [`WindowMirror::drawn`] gives what it draws.
fn exported(device: &mut Device, window: WindowId) -> Option<String> {
    let text = device.host().text_to_export(window)?;
    let paragraphs: Vec<&str> = text.paragraphs().iter().map(ExchangeParagraph::text).collect();
    Some(paragraphs.join("¶"))
}

fn provisional(local: u64) -> WindowCharId {
    WindowCharId::Provisional(ProvisionalId { session: 1, local })
}

fn typing(after: WindowCharId, remove: Option<(WindowCharId, WindowCharId)>, text: &str) -> TextEdit {
    TextEdit {
        after: Some(after),
        remove,
        text: text.to_owned(),
    }
}

/// Must not break: E18.10. The key risk of an export: the file lacks the words Ana typed just now, or what her window shows of
/// others' typing, or has what was deleted. After each edit, both windows export what they draw. "The words Ana typed just now".
#[test]
fn must_not_break_each_window_exports_what_it_draws_while_one_types() {
    let mut ana = Device::new("exports", &["Dear Ben,", "Meet me at noon."]);
    let (window, shown) = ana.attach_shown();
    let mut types = WindowMirror::new(window, &shown);
    let (window, shown) = ana.attach_shown();
    let mut other = WindowMirror::new(window, &shown);
    let (me, noon) = (ana.after("me"), ana.after("noon"));
    let steps = [
        (typing(noon, None, " sharp"), "Dear Ben,¶Meet me at noon sharp."),
        (
            typing(provisional(1), Some((provisional(2), provisional(6))), "x"),
            "Dear Ben,¶Meet me at noon x.",
        ),
        // Characters that were there before are deleted while the lock session lives: the other window still holds them.
        (typing(me, None, " and Cem"), "Dear Ben,¶Meet me and Cem at noon x."),
    ];
    for (edit, reads) in steps {
        let (done, events) = ana.edit(types.window(), edit);
        assert!(done.is_ok(), "{done:?}");
        types.apply(&events);
        other.apply(&events);
        for mirror in [&types, &other] {
            assert_eq!(mirror.drawn(), reads);
            assert_eq!(exported(&mut ana, mirror.window()).as_deref(), Some(reads));
        }
    }
    // Once the session ends, the text is the same.
    let events = ana.tick(200);
    other.apply(&events);
    assert_eq!(other.previews(), []);
    assert_eq!(
        exported(&mut ana, other.window()).as_deref(),
        Some("Dear Ben,¶Meet me and Cem at noon x.")
    );
}

/// "What Ana deleted isn't in the file" while she still types, and "The document stays as it is".
#[test]
fn an_export_ends_no_lock_session_and_makes_no_step() {
    let mut ana = Device::new("exports-nothing-changes", &["Hi"]);
    let window = ana.attach();
    let hi = ana.after("Hi");
    let (_, _) = ana.edit(window, typing(hi, None, " Ben is late"));
    let (_, _) = ana.edit(
        window,
        typing(provisional(1), Some((provisional(2), provisional(12))), "there"),
    );
    let before = (ana.host().version_vector().clone(), ana.deadline());
    assert_eq!(exported(&mut ana, window).as_deref(), Some("Hi there"));
    let after = (ana.host().version_vector().clone(), ana.deadline());
    assert_eq!(after, before);
    // She types on at a place that only the live session knows.
    let (done, _) = ana.edit(window, typing(provisional(17), None, "!"));
    assert!(done.is_ok(), "{done:?}");
    assert_eq!(exported(&mut ana, window).as_deref(), Some("Hi there!"));
    assert!(!ana.ben_text().contains(PARAGRAPH_BREAK));
}

/// A window that was let go has no text to give, rather than an empty one.
#[test]
fn a_window_that_left_exports_nothing() {
    let mut ana = Device::new("exports-left", &["Hi"]);
    let window = ana.attach();
    ana.detach(window);
    assert_eq!(exported(&mut ana, window), None);
}

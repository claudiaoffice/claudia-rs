use claudia_core::replication::{Dot, OpeningId};

use super::*;

const ANA: OpeningId = OpeningId::from_random(0xa11a);

fn dot(counter: u64) -> Dot {
    Dot { opening: ANA, counter }
}

fn preview(session: u64, text: &str) -> TypingPreview {
    TypingPreview {
        id: PreviewId::Session(session),
        typist: Typist::OwnWindow,
        after: Some(dot(1)),
        char_range: Some((dot(2), dot(4))),
        text: text.to_owned(),
        caret: 1,
    }
}

fn live(window: WindowId, session: u64, text: &str, stretch: Vec<Dot>) -> LiveText {
    LiveText {
        window,
        session,
        cursor: text.chars().count(),
        before_stretch: Some(dot(1)),
        stretch,
        locked_text: text
            .chars()
            .zip(10..)
            .map(|(character, counter)| (crate::host::WindowCharId::Real(dot(counter)), character))
            .collect(),
    }
}

/// The sets sent to each window by one refresh.
fn refreshed(previews: &mut Previews) -> Vec<(WindowId, WindowEvent)> {
    let mut output = Vec::new();
    previews.refresh(&mut output);
    output
}

#[test]
fn a_preview_that_comes_late_or_twice_is_ignored() {
    let mut previews = Previews::default();
    let other = WindowId(1);
    assert_eq!(previews.welcome(other), []);
    previews.offer(2, None, preview(1, "two"));
    previews.offer(1, None, preview(1, "one"));
    previews.offer(2, None, preview(1, "two again"));
    assert_eq!(
        previews.shown_to(other).cloned().collect::<Vec<_>>(),
        [preview(1, "two")]
    );
    previews.offer(3, None, preview(1, "three"));
    assert_eq!(
        previews.shown_to(other).cloned().collect::<Vec<_>>(),
        [preview(1, "three")]
    );
}

#[test]
fn a_window_is_sent_its_set_only_when_it_changed_and_never_the_session_it_types_in() {
    let mut previews = Previews::default();
    let (typing, other) = (WindowId(0), WindowId(1));
    previews.welcome(typing);
    previews.welcome(other);
    previews.own(Some(&live(typing, 1, "ab", vec![dot(2)])));
    let sent = refreshed(&mut previews);
    let [(to, WindowEvent::Previews(shown))] = sent.as_slice() else {
        panic!("one set, to the other window: {sent:?}");
    };
    assert_eq!(*to, other);
    assert_eq!(
        shown.first().map(|preview| (preview.text.as_str(), preview.caret)),
        Some(("ab", 2))
    );
    previews.own(Some(&live(typing, 1, "ab", vec![dot(2)])));
    assert_eq!(refreshed(&mut previews), [], "nothing changed");
    previews.own(None);
    assert_eq!(refreshed(&mut previews), [(other, WindowEvent::Previews(Vec::new()))]);
}

#[test]
fn the_own_session_is_numbered_on_at_each_change_and_forgotten_once_it_ended() {
    let mut previews = Previews::default();
    let typing = WindowId(0);
    previews.own(Some(&live(typing, 1, "a", vec![dot(2)])));
    previews.own(Some(&live(typing, 1, "a", vec![dot(2)])));
    previews.own(Some(&live(typing, 1, "ab", vec![dot(2)])));
    let numbers: Vec<u64> = previews.latest.values().map(|kept| kept.number).collect();
    assert_eq!(numbers, [2]);
    // A late preview of the same session, numbered before, is ignored.
    previews.offer(1, Some(typing), preview(1, "a"));
    assert_eq!(
        previews
            .shown_to(WindowId(1))
            .next()
            .map(|preview| preview.text.clone()),
        Some("ab".to_owned())
    );
    previews.own(Some(&live(typing, 2, "c", vec![dot(2)])));
    let ids: Vec<PreviewId> = previews.latest.keys().copied().collect();
    assert_eq!(ids, [PreviewId::Session(2)]);
}

#[test]
fn a_preview_that_holds_nothing_that_was_there_and_reads_nothing_is_not_shown() {
    let mut previews = Previews::default();
    let typing = WindowId(0);
    previews.own(Some(&live(typing, 1, "", Vec::new())));
    assert_eq!(previews.shown_to(WindowId(1)).cloned().collect::<Vec<_>>(), []);
    previews.own(Some(&live(typing, 1, "", vec![dot(2)])));
    let [shown] = previews
        .shown_to(WindowId(1))
        .cloned()
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    assert_eq!((shown.char_range, shown.text.as_str()), (Some((dot(2), dot(2))), ""));
    previews.own(Some(&live(typing, 1, "x", Vec::new())));
    let [shown] = previews
        .shown_to(WindowId(1))
        .cloned()
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    assert_eq!((shown.char_range, shown.after), (None, Some(dot(1))));
}

#[test]
fn a_window_that_left_is_sent_nothing_more() {
    let mut previews = Previews::default();
    let (typing, gone) = (WindowId(0), WindowId(1));
    previews.welcome(gone);
    previews.forget(gone);
    previews.own(Some(&live(typing, 1, "ab", vec![dot(2)])));
    assert_eq!(refreshed(&mut previews), []);
    let mut output = Vec::new();
    previews.retire(&mut output);
    assert_eq!(output, []);
}

/// D3133: a preview whose place changed, as when the branch no longer holds the character before its stretch, is taken
/// out before the text event that may delete that character, and comes back in its new place after it.
#[test]
fn a_preview_whose_place_changed_is_taken_out_before_the_text_and_sent_again_after() {
    let mut previews = Previews::default();
    let (typing, other) = (WindowId(0), WindowId(1));
    previews.welcome(other);
    previews.own(Some(&live(typing, 1, "ab", vec![dot(2), dot(3)])));
    refreshed(&mut previews);
    // A keystroke changes only the text: nothing goes before the text event.
    previews.own(Some(&live(typing, 1, "abc", vec![dot(2), dot(3)])));
    let mut before_text = Vec::new();
    previews.retire(&mut before_text);
    assert_eq!(before_text, []);
    refreshed(&mut previews);
    // The first character of the stretch is gone from the branch: the range changes.
    previews.own(Some(&live(typing, 1, "abc", vec![dot(3)])));
    previews.retire(&mut before_text);
    assert_eq!(before_text, [(other, WindowEvent::Previews(Vec::new()))]);
    let after_text = refreshed(&mut previews);
    let [(_, WindowEvent::Previews(shown))] = after_text.as_slice() else {
        panic!("the new place after the text: {after_text:?}");
    };
    assert_eq!(
        shown.first().and_then(|preview| preview.char_range),
        Some((dot(3), dot(3)))
    );
}

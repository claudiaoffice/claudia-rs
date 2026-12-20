use claudia_core::replication::{Dot, OpeningId};

use super::*;

const ANA: OpeningId = OpeningId::from_random(0xa11a);

fn dot(counter: u64) -> Dot {
    Dot { opening: ANA, counter }
}

fn preview(session: u64, text: &str) -> TypingPreview {
    TypingPreview {
        id: PreviewId::Session(session),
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
    assert_eq!(previews.set_for(other), [preview(1, "two")]);
    previews.offer(3, None, preview(1, "three"));
    assert_eq!(previews.set_for(other), [preview(1, "three")]);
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
            .set_for(WindowId(1))
            .first()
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
    assert_eq!(previews.set_for(WindowId(1)), []);
    previews.own(Some(&live(typing, 1, "", vec![dot(2)])));
    let [shown] = previews.set_for(WindowId(1)).try_into().unwrap();
    assert_eq!((shown.char_range, shown.text.as_str()), (Some((dot(2), dot(2))), ""));
    previews.own(Some(&live(typing, 1, "x", Vec::new())));
    let [shown] = previews.set_for(WindowId(1)).try_into().unwrap();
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

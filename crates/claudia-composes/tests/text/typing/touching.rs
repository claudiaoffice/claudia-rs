//! Whether an edit of the device's other window touches the characters the live session holds (D3120; the design
//! skeleton, §2.1 step 4): the characters it removes, and the character it puts text after. The document host refuses
//! such an edit, since the claim is the device's own and the kernel would let it through.

use claudia_composes::TextTyping;
use claudia_core::replication::{Replica, SessionChar};

use super::failing_store::Failing;

use super::{SECOND, command, kept, on_failing_store, replace, typing};
use crate::common::HER;

/// Ana's replica of "¶hello world¶second line", with a session live on "world" (ANA 8–12) and the space before it
/// (ANA 7), "!" typed after the "d".
#[expect(clippy::expect_used, reason = "a test helper: nothing holds the words")]
fn session_on_world() -> (Replica<Failing>, TextTyping) {
    let (mut ana, _) = on_failing_store();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    (ana, typing)
}

#[test]
fn text_put_after_a_held_character_touches_the_session() {
    let (mut ana, typing) = session_on_world();
    assert!(typing.touches_live_session(&mut ana, &command(HER, Some(kept(9)), None, "x")));
}

#[test]
fn text_put_after_the_character_before_the_stretch_touches_the_session() {
    let (mut ana, typing) = session_on_world();
    assert!(typing.touches_live_session(&mut ana, &command(HER, Some(kept(7)), None, "x")));
}

#[test]
fn text_put_after_a_character_outside_the_held_ones_does_not_touch_the_session() {
    let (mut ana, typing) = session_on_world();
    assert!(!typing.touches_live_session(&mut ana, &command(HER, Some(kept(6)), None, "x")));
    assert!(
        !typing.touches_live_session(&mut ana, &command(HER, None, None, "x")),
        "the head of the text"
    );
}

#[test]
fn removing_a_held_character_touches_the_session() {
    let (mut ana, typing) = session_on_world();
    let held = kept(10);
    assert!(typing.touches_live_session(&mut ana, &command(HER, Some(kept(9)), Some((held, held)), "")));
}

#[test]
fn a_removal_that_reaches_over_the_held_characters_touches_the_session() {
    let (mut ana, typing) = session_on_world();
    assert!(typing.touches_live_session(&mut ana, &command(HER, Some(kept(4)), Some((kept(5), kept(14))), "")));
    assert!(
        typing.touches_live_session(&mut ana, &command(HER, Some(kept(4)), Some((kept(14), kept(5))), "")),
        "ends in either order"
    );
}

/// Backspace at the start of "second line" deletes its break, after the last held character: no text goes in, so the
/// character it is after is not touched (D3121), and the break is not held.
#[test]
fn a_removal_after_a_held_character_that_puts_no_text_in_does_not_touch_the_session() {
    let (mut ana, typing) = session_on_world();
    let second = SessionChar::Dot(SECOND);
    assert!(!typing.touches_live_session(&mut ana, &command(HER, Some(kept(12)), Some((second, second)), "")));
}

#[test]
fn nothing_touches_a_session_that_is_not_live() {
    let (mut ana, _) = on_failing_store();
    assert!(!typing().touches_live_session(&mut ana, &command(HER, Some(kept(9)), None, "x")));
}

/// A session at the head of the text, before the first paragraph break, holds nothing (D3073): nothing touches it.
#[test]
fn nothing_touches_a_session_that_holds_nothing() {
    let mut ana = super::failing::on_failing(&crate::common::compose().0);
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, None, None, "x"), 1).expect("nothing holds it");
    let first = SessionChar::Dot(crate::common::FIRST);
    assert!(!typing.touches_live_session(&mut ana, &command(HER, Some(first), None, "y")));
}

/// A removal one end of which is not in the text names nothing that is held; the edit is refused as not found later.
#[test]
fn a_removal_with_an_end_not_here_touches_nothing() {
    let (mut ana, typing) = session_on_world();
    let missing = SessionChar::Dot(crate::common::dot(crate::common::ANA, 999));
    assert!(!typing.touches_live_session(&mut ana, &command(HER, Some(kept(4)), Some((kept(5), missing)), "")));
    assert!(!typing.touches_live_session(&mut ana, &command(HER, Some(kept(4)), Some((missing, kept(5))), "")));
}

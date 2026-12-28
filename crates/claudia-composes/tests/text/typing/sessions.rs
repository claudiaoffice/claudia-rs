//! Characters typed and deleted inside a lock session (D3120): the session holds words of the caret's paragraph, and
//! nothing reaches the history until it ends.

use claudia_composes::{TypingError, TypingFailure};
use claudia_core::replication::{AllowAll, Branch, MakeError, Replica, Session, SessionChar};

use super::{command, kept, replace, shown, two_paragraphs, typing};
use crate::common::{ANA, HER, HIM, dot};

/// A keystroke begins a session on the words around the caret, in the caret's paragraph only; the history keeps
/// nothing yet, and the caret is the character typed, by its local number.
#[test]
fn typing_a_character_begins_a_session_on_the_words_around_the_caret() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    let typed = replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    assert_eq!(typed.caret, Some(SessionChar::Local(1)));
    assert_eq!(typed.step, None);
    assert_eq!(typed.ended, None);
    let session = typing.live().expect("a session is live");
    assert_eq!(
        session.preview(),
        "world!",
        "one word before the caret; the next paragraph is not held"
    );
    assert_eq!(shown(&ana), "¶hello world¶second line", "nothing is in the history yet");
}

#[test]
fn typing_on_after_the_last_character_typed_stays_in_the_session() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    let claim = typing.live().and_then(Session::claim);
    let typed = replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(SessionChar::Local(1)), None, "?!"),
        1,
    )
    .expect("the session holds it");
    assert_eq!(typed.caret, Some(SessionChar::Local(3)));
    assert_eq!(typing.live().and_then(Session::claim), claim, "no new claim");
    assert_eq!(typing.live().map(Session::preview).as_deref(), Some("world!?!"));
}

/// Backspace deletes the character before the caret: one typed in the session is gone; a kept one goes at the end.
#[test]
fn backspace_in_the_session_deletes_the_character_before_the_caret() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!?"), 1).expect("nothing holds it");
    let local = SessionChar::Local(2);
    let typed = replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(SessionChar::Local(1)), Some((local, local)), ""),
        1,
    )
    .expect("the session holds it");
    assert_eq!(typed.caret, Some(SessionChar::Local(1)));
    let typed = replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(kept(11)), Some((kept(12), kept(12))), ""),
        1,
    )
    .expect("the session holds it");
    assert_eq!(typed.caret, Some(kept(11)));
    assert_eq!(
        typing.live().map(Session::preview).as_deref(),
        Some("worl!"),
        "the new character stays"
    );
    let ended = typing.end_session(&mut ana, 9, &AllowAll).expect("the store keeps it");
    assert!(ended.ended.is_some_and(|ended| ended.names == [(1, dot(ANA, 25))]));
    assert_eq!(shown(&ana), "¶hello worl!¶second line");
}

/// Delete deletes the character after the caret, which stays where it is.
#[test]
fn delete_in_the_session_deletes_the_character_after_the_caret() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    let typed = replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(kept(7)), Some((kept(8), kept(8))), ""),
        1,
    )
    .expect("nothing holds it");
    assert_eq!(typed.caret, Some(kept(7)));
    assert_eq!(typing.live().map(Session::preview).as_deref(), Some("hello orld"));
    typing.end_session(&mut ana, 9, &AllowAll).expect("the store keeps it");
    assert_eq!(shown(&ana), "¶hello orld¶second line");
}

/// A selection typed over inside the session's paragraph is deleted, and the text goes where it was.
#[test]
fn a_selection_typed_over_goes_where_the_selection_was() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    let typed = replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(kept(6)), Some((kept(12), kept(8))), "-W"),
        1,
    )
    .expect("nothing holds it");
    assert_eq!(typed.caret, Some(SessionChar::Local(2)));
    typing.end_session(&mut ana, 9, &AllowAll).expect("the store keeps it");
    assert_eq!(
        shown(&ana),
        "¶hello-W ¶second line",
        "the text goes after the character named"
    );
}

/// Typing outside the locked text ends the session, which leaves its result, and claims the new place.
#[test]
fn typing_elsewhere_ends_the_session_and_begins_another() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    let typed = replace(&mut typing, &mut ana, &command(HER, Some(kept(20)), None, "X"), 2).expect("nothing holds it");
    let ended = typed.ended.expect("the first session ended");
    assert_eq!(ended.names, [(1, dot(ANA, 25))]);
    assert_eq!(shown(&ana), "¶hello world!¶second line");
    assert_eq!(typing.live().map(Session::preview).as_deref(), Some("second Xline"));
    assert_eq!(ana.claims(&Branch::Main).len(), 1, "the first claim is released");
}

/// D3120: a local number typed and deleted again, or never given, names nothing; the command changes nothing.
#[test]
fn a_character_not_here_is_not_found_and_nothing_changes() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!?"), 1).expect("nothing holds it");
    let gone = SessionChar::Local(2);
    replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(SessionChar::Local(1)), Some((gone, gone)), ""),
        1,
    )
    .expect("the session holds it");
    for after in [
        gone,
        SessionChar::Local(7),
        SessionChar::Dot(dot(crate::common::BEN, 1)),
    ] {
        let refused = replace(&mut typing, &mut ana, &command(HER, Some(after), None, "¶"), 2);
        assert_eq!(
            refused.map_err(|error| (error.ended, error.why)),
            Err((None, TypingFailure::NotFound))
        );
    }
    assert_eq!(
        typing.live().map(Session::preview).as_deref(),
        Some("world!"),
        "the session lives on"
    );
}

/// Typing in words someone else holds is refused, as `locked`.
#[test]
fn typing_where_someone_else_holds_the_words_is_refused() {
    let (mut ana, mut ben) = two_paragraphs();
    let mut his = typing();
    replace(&mut his, &mut ben, &command(HIM, Some(kept(20)), None, "X"), 1).expect("nothing holds it");
    for entry in ben.lock_entries() {
        ana.receive_lock(entry.clone(), &AllowAll).expect("the store keeps it");
    }
    let mut hers = typing();
    let refused = replace(&mut hers, &mut ana, &command(HER, Some(kept(21)), None, "Y"), 2).map_err(|error| *error);
    assert!(matches!(
        refused,
        Err(TypingError {
            made: None,
            locks: _,
            ended: None,
            why: TypingFailure::Make(MakeError::Held { .. })
        })
    ));
    assert!(hers.live().is_none());
}

/// D3120: every command taken in is saved before it returns, so a crash loses no letter answered.
#[test]
fn what_is_typed_is_saved_before_the_command_returns() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(SessionChar::Local(1)), None, "?"),
        1,
    )
    .expect("held");
    let mut reopened = Replica::open(super::REOPENED, ana.store().clone(), &AllowAll).expect("the store opens");
    reopened.recover(&[ANA], 5, &AllowAll).expect("the store keeps it");
    assert_eq!(shown(&reopened), "¶hello world!?¶second line");
}

/// A caret after a character deleted before the session began: the session, which holds visible characters only,
/// puts the text where the tombstone stands.
#[test]
fn typing_after_a_character_deleted_before_goes_where_it_stood() {
    let (mut ana, _) = two_paragraphs();
    crate::common::make(&mut ana, HER, vec![crate::common::delete(ANA, 8, 8)]);
    let mut typing = typing();
    let typed = replace(&mut typing, &mut ana, &command(HER, Some(kept(8)), None, "W"), 1).expect("nothing holds it");
    assert_eq!(typed.caret, Some(SessionChar::Local(1)));
    typing.end_session(&mut ana, 9, &AllowAll).expect("the store keeps it");
    assert_eq!(shown(&ana), "¶hello World¶second line");
}

/// After a character the same command deletes, the text goes where the deleted characters were.
#[test]
fn typing_after_a_character_the_command_deletes_goes_where_it_was() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "ab"), 1).expect("nothing holds it");
    let (a, b) = (SessionChar::Local(1), SessionChar::Local(2));
    let typed = replace(&mut typing, &mut ana, &command(HER, Some(b), Some((a, b)), "X"), 1).expect("held");
    assert_eq!(typed.caret, Some(SessionChar::Local(3)));
    assert_eq!(typing.live().map(Session::preview).as_deref(), Some("worldX"));
}

/// D3073: characters before the first break belong to the first paragraph; a session there holds them only.
#[test]
fn typing_before_the_first_break_holds_the_characters_there_only() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, None, None, "ab"), 1).expect("nothing holds the head");
    assert_eq!(typing.live().and_then(Session::before_stretch), None);
    let typed = replace(&mut typing, &mut ana, &command(HER, None, None, "c"), 2).expect("the session holds the head");
    assert_eq!(typed.ended, None);
    typing.end_session(&mut ana, 9, &AllowAll).expect("the store keeps it");
    assert_eq!(shown(&ana), "cab¶hello world¶second line");
}

/// A caret after a deleted character with nothing visible before it is the head.
#[test]
fn typing_after_a_deleted_first_character_goes_to_the_head() {
    let (mut ana, _) = two_paragraphs();
    let x = crate::common::make(&mut ana, HER, vec![crate::common::insert(None, "x")]);
    crate::common::make(&mut ana, HER, vec![crate::common::delete(ANA, x.counter, x.counter)]);
    let mut typing = typing();
    replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(SessionChar::Dot(x)), None, "y"),
        1,
    )
    .expect("nothing holds it");
    assert_eq!(
        typing.live().and_then(Session::before_stretch),
        None,
        "the session starts at the head"
    );
    typing.end_session(&mut ana, 9, &AllowAll).expect("the store keeps it");
    assert_eq!(shown(&ana), "y¶hello world¶second line");
}

/// Another author typing in the live session's words on the same device does not type into that session: it ends,
/// and the other author is refused where the claim of the first held the words, since a claimant is an author and an
/// opening.
#[test]
fn another_author_does_not_type_into_the_live_session() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    let typed = replace(
        &mut typing,
        &mut ana,
        &command(HIM, Some(SessionChar::Local(1)), None, "?"),
        2,
    )
    .expect("the first session's claim is released before the second claims");
    assert!(typed.ended.is_some(), "her session ended first");
    assert_eq!(typing.live().map(Session::author), Some(HIM));
}

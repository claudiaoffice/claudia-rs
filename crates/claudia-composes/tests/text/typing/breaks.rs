//! Edits of a paragraph break, each a step of its own once the live session ended (D3121): Enter, Enter at a
//! paragraph's very start, Backspace at a paragraph's start, Delete at its end, a selection across a break.

use claudia_composes::{Paragraph, TypingError, TypingFailure, paragraphs};
use claudia_core::replication::{AllowAll, Dot, DotRange, MakeError, Primitive, SessionChar};

use super::{SECOND, command, kept, replace, shown, two_paragraphs, typing};
use crate::common::{ANA, FIRST, HER, HIM, body, dot, exchange, key};

/// The ids of the paragraphs of `replica`'s body, with their text.
fn read(replica: &claudia_core::replication::Replica) -> Vec<(Dot, String)> {
    paragraphs(&body(replica))
        .into_iter()
        .map(|Paragraph { id, chunks }| (id, chunks.into_iter().map(|chunk| chunk.text).collect()))
        .collect()
}

/// Enter ends the live session, whose result comes first, and puts in a break as one step; the caret is the break.
#[test]
fn enter_ends_the_session_and_puts_in_a_break_as_a_step_of_its_own() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, Some(kept(6)), None, ","), 1).expect("nothing holds it");
    let typed = replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(SessionChar::Local(1)), None, "¶"),
        2,
    )
    .expect("nothing holds it");
    let ended = typed.ended.expect("the session ended first");
    assert_eq!(ended.names, [(1, dot(ANA, 25))]);
    let step = typed.step.expect("a step of its own");
    assert_eq!(
        step.payload.0,
        [Primitive::Insert {
            sequence: key(),
            after: Some(dot(ANA, 25)),
            text: "\u{2029}".to_owned(),
        }],
        "the comma's provisional name is its dot by now"
    );
    assert_eq!(typed.caret, Some(SessionChar::Dot(step.id)));
    assert!(typing.live().is_none(), "typing that follows begins a new session");
    assert_eq!(shown(&ana), "¶hello,¶ world¶second line");
}

/// D3121: Enter at a paragraph's very start puts the new break before the paragraph's break, so the text keeps its
/// paragraph's id and the new, empty paragraph is above. The core cannot tell this command from Enter at the end of
/// the paragraph above, so it answers the new break as the caret, as for any text put in; the window keeps its caret
/// after the paragraph's break, as D3121 says, and passes over the answer's (D3125).
#[test]
fn enter_at_a_paragraphs_very_start_puts_an_empty_paragraph_above() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    let typed = replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "¶"), 1).expect("nothing holds it");
    let new = dot(ANA, 25);
    assert_eq!(
        typed.caret,
        Some(SessionChar::Dot(new)),
        "the core answers the last character put in; the window's caret stays after the paragraph's break"
    );
    assert_eq!(
        read(&ana),
        [
            (FIRST, "hello world".to_owned()),
            (new, String::new()),
            (SECOND, "second line".to_owned())
        ]
    );
}

/// D3121, D3122: Enter at the start of the first paragraph puts the new break at the head of the text.
#[test]
fn enter_at_the_start_of_the_first_paragraph_puts_a_break_at_the_head() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    let typed = replace(&mut typing, &mut ana, &command(HER, None, None, "¶"), 1).expect("nothing holds the head");
    let new = dot(ANA, 25);
    assert_eq!(typed.caret, Some(SessionChar::Dot(new)));
    assert_eq!(
        read(&ana)[..2],
        [(new, String::new()), (FIRST, "hello world".to_owned())]
    );
}

/// D3034: Backspace at a paragraph's start deletes its break, and the paragraph joins the one above.
#[test]
fn backspace_at_a_paragraphs_start_joins_it_to_the_one_above() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    let second = SessionChar::Dot(SECOND);
    let typed = replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(kept(12)), Some((second, second)), ""),
        1,
    )
    .expect("nothing holds it");
    assert!(typed.step.is_some());
    assert_eq!(typed.caret, Some(kept(12)));
    assert_eq!(read(&ana), [(FIRST, "hello worldsecond line".to_owned())]);
}

/// Delete at a paragraph's end deletes the next break; the caret's character, typed in the live session, is named
/// by its dot once the session ended.
#[test]
fn delete_at_a_paragraphs_end_joins_the_next_one_to_it() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    let second = SessionChar::Dot(SECOND);
    let typed = replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(SessionChar::Local(1)), Some((second, second)), ""),
        2,
    )
    .expect("nothing holds it");
    assert_eq!(typed.caret, Some(SessionChar::Dot(dot(ANA, 25))));
    assert_eq!(shown(&ana), "¶hello world!second line");
}

/// A selection across a break, typed over, is deleted in one step together with what is typed in its place; an end
/// typed in the live session is named by its dot by then.
#[test]
fn a_selection_across_a_break_typed_over_is_one_step() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    let typed = replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(kept(12)), Some((SessionChar::Local(1), kept(14))), "X"),
        2,
    )
    .expect("nothing holds it");
    let step = typed.step.expect("a step of its own");
    let range = |first, last| DotRange {
        opening: ANA,
        first,
        last,
    };
    assert_eq!(
        step.payload.0[0],
        Primitive::Delete {
            sequence: key(),
            ranges: vec![range(25, 25), range(13, 14)],
        },
        "the '!' typed in the session, then the break and the 's', as ranges of consecutive dots"
    );
    assert_eq!(step.payload.0.len(), 2, "one delete and one insert");
    assert_eq!(typed.caret, Some(SessionChar::Dot(step.id)));
    assert_eq!(shown(&ana), "¶hello worldXecond line");
}

/// D3121's cost: Enter at a paragraph's very start puts its break after the last character of the paragraph above,
/// so it is refused while someone else holds the end of that paragraph; the live session ended before still counts.
#[test]
fn enter_at_a_paragraphs_start_is_refused_while_someone_holds_the_end_above() {
    let (mut ana, mut ben) = two_paragraphs();
    let mut his = typing();
    replace(&mut his, &mut ben, &command(HIM, Some(kept(12)), None, "?"), 1).expect("nothing holds it");
    for entry in ben.lock_entries() {
        ana.receive_lock(entry.clone(), &AllowAll).expect("the store keeps it");
    }
    let mut hers = typing();
    replace(&mut hers, &mut ana, &command(HER, Some(kept(20)), None, "X"), 2).expect("nothing holds it");
    let refused = replace(&mut hers, &mut ana, &command(HER, Some(kept(12)), None, "¶"), 3).map_err(|error| *error);
    let Err(TypingError {
        made: None,
        locks: _,
        ended: Some(ended),
        why: TypingFailure::Make(MakeError::Held { .. }),
    }) = refused
    else {
        panic!("refused as held, after ending her session: {refused:?}");
    };
    assert!(ended.step.is_some(), "her \"X\" is in the history");
    exchange(&mut ana, &mut ben);
    let ended = his.end_session(&mut ben, 4, &AllowAll).expect("the store keeps it");
    assert!(ended.ended.is_some());
    exchange(&mut ana, &mut ben);
    assert_eq!(shown(&ana), "¶hello world?¶second Xline");
    assert_eq!(shown(&ben), shown(&ana));
}

/// A range that holds no visible character deletes nothing, so it reaches across no break: the command goes into a
/// session at the caret.
#[test]
fn a_range_of_a_tombstone_beyond_a_break_deletes_nothing() {
    let (mut ana, _) = two_paragraphs();
    crate::common::make(&mut ana, HER, vec![crate::common::delete(ANA, 14, 14)]);
    let mut typing = typing();
    let typed = replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(kept(12)), Some((kept(14), kept(14))), ""),
        1,
    )
    .expect("nothing holds it");
    assert_eq!((typed.step, typed.caret), (None, Some(kept(12))));
    assert_eq!(
        typing
            .live()
            .map(claudia_core::replication::Session::preview)
            .as_deref(),
        Some("world")
    );
}

/// A step of its own that only deletes answers the visible character before its caret's: the character the caret
/// was after may be among those deleted.
#[test]
fn a_delete_across_a_break_answers_the_visible_character_before_the_caret() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    let second = SessionChar::Dot(SECOND);
    let typed = replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(kept(12)), Some((kept(11), second)), ""),
        1,
    )
    .expect("nothing holds it");
    assert!(typed.step.is_some());
    assert_eq!(
        typed.caret,
        Some(kept(10)),
        "the 'l' and the 'd' are gone; the 'r' is before the caret"
    );
    assert_eq!(shown(&ana), "¶hello worsecond line");
}

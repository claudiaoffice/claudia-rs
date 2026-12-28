//! A session's result on the branch of a device apart (D3120, Taiga #1115), set here as the document host will once it
//! can: the branch from main's heads, which leave out a step hidden behind a claim. And what typing a paste costs
//! (D3079), counted in slots the lookups visit, with its session units, and the saved session holding them.

use std::cell::Cell;

use super::Session;
use crate::replication::{AllowAll, AuthorId, Branch, Dot, DotRange, Key, OpeningId, Primitive, Primitives, Replica};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
const CARL: OpeningId = OpeningId::from_random(0xca11);

thread_local! {
    /// How many slots the session's lookups visited on this thread, for the cost guard of a paste.
    pub(super) static VISITED: Cell<usize> = const { Cell::new(0) };
}

fn body() -> Key {
    Key::of_document("body")
}

fn insert(after: Option<Dot>, text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: body(),
        after,
        text: text.to_owned(),
    }])
}

fn shown(replica: &mut Replica, branch: &Branch) -> String {
    replica
        .branch(branch)
        .content()
        .text(&body())
        .map_or_else(String::new, crate::replication::Sequence::text)
}

#[test]
fn a_result_made_apart_names_only_what_the_branch_from_mains_heads_holds() {
    let mut ana = Replica::new(ANA);
    ana.create(AuthorId(1), 0, insert(None, "hello world"), &AllowAll)
        .expect("an empty replica creates a document");
    let (mut ben, mut carl) = (Replica::new(BEN), Replica::new(CARL));
    for step in ana.history().steps().to_vec() {
        let Ok(_) = ben.receive(step.clone(), &AllowAll);
        let Ok(_) = carl.receive(step, &AllowAll);
    }
    let d = Dot {
        opening: ANA,
        counter: 11,
    };
    let x = carl
        .make(AuthorId(3), 0, insert(Some(d), "x"), &AllowAll)
        .expect("nothing holds it")
        .clone();
    let Ok(_) = ana.receive(x, &AllowAll);
    let held = vec![DotRange {
        opening: ANA,
        first: 7,
        last: 11,
    }];
    let his = ben
        .claim(AuthorId(2), 0, &Branch::Main, held)
        .expect("nothing holds it")
        .clone();
    let mut session = ana
        .begin_session(AuthorId(1), 0, &Branch::Main, body(), 6..12, 6)
        .expect("nothing holds it");
    session.type_text("y", 1);
    let Ok(_) = ana.receive_lock(his, &AllowAll);
    // The device counts itself apart: its session goes onto the branch from main's heads (D3120), the hidden step not
    // added to them.
    session.branch = Branch::From(ana.main().heads().clone());
    let result = ana
        .end_session(&mut session, 2, &AllowAll)
        .expect("the store keeps it")
        .and_then(|ended| ended.step)
        .expect("a result");
    assert_eq!(result.payload, insert(Some(d), "y"));
    assert_eq!(result.branch, result.id, "it starts the branch");
    assert_eq!(shown(&mut ana, &Branch::Id(result.id)), "hello worldy");
}

/// Leaving characters out keeps the cursor between the same characters: one deleted before it and kept still counts
/// for nothing, one left out before it no more.
#[test]
fn leaving_characters_out_keeps_the_cursor_between_the_same_characters() {
    let mut ana = Replica::new(ANA);
    ana.create(AuthorId(1), 0, insert(None, "abcd"), &AllowAll)
        .expect("an empty replica creates a document");
    let mut session = ana
        .begin_session(AuthorId(1), 0, &Branch::Main, body(), 0..4, 3)
        .expect("nothing holds it");
    assert!(session.backspace(1), "\"c\" is deleted, the cursor after \"b\"");
    let b = Dot {
        opening: ANA,
        counter: 2,
    };
    session.keep_only(|_| true, None);
    assert_eq!(
        session.cursor(),
        2,
        "after \"ab\", the deleted \"c\" counting for nothing"
    );
    session.keep_only(|dot| dot != b, None);
    assert_eq!((session.preview(), session.cursor()), ("ad".to_owned(), 1));
}

/// Protocol 4's `limits.max_text`: the longest text a window sends at once.
const MAX_TEXT: usize = 32_767;

/// Typing a paste of the longest text a window sends costs work in proportion to its length: the
/// lookups visit a few slots per character, not every slot of the locked text for each one.
#[test]
fn a_paste_visits_each_slot_a_few_times_not_once_per_character() {
    let mut ana = Replica::new(ANA);
    ana.create(AuthorId(1), 0, insert(None, "abcd"), &AllowAll)
        .expect("an empty replica creates a document");
    let mut session = ana
        .begin_session(AuthorId(1), 0, &Branch::Main, body(), 0..4, 2)
        .expect("nothing holds it");
    let paste = "x".repeat(MAX_TEXT);
    VISITED.with(|visited| visited.set(0));
    assert_eq!(session.type_text(&paste, 1), Some(1));
    let visited = VISITED.with(Cell::get);
    assert!(
        visited <= 2 * (MAX_TEXT + 4),
        "{visited} slots visited for {MAX_TEXT} characters"
    );
    assert_eq!(session.preview(), format!("ab{paste}cd"));
    assert_eq!(session.cursor(), MAX_TEXT + 2);
}

/// A paste of words typed at once undoes a word at a time, as typed one by one, each undo bringing back the cursor too,
/// and redoes them again: each session unit holds the characters typed in it (D3079).
#[test]
fn a_paste_of_words_undoes_and_redoes_a_word_at_a_time() {
    let mut ana = Replica::new(ANA);
    ana.create(AuthorId(1), 0, insert(None, "abcd"), &AllowAll)
        .expect("an empty replica creates a document");
    let mut session = ana
        .begin_session(AuthorId(1), 0, &Branch::Main, body(), 0..4, 2)
        .expect("nothing holds it");
    assert_eq!(session.type_text("one two three", 1), Some(1));
    let steps = [("abone twocd", 9), ("abonecd", 5), ("abcd", 2)];
    for (preview, cursor) in steps {
        assert!(session.undo());
        assert_eq!((session.preview(), session.cursor()), (preview.to_owned(), cursor));
    }
    assert!(!session.undo(), "three words, three units");
    for (preview, cursor) in steps.into_iter().rev().skip(1) {
        assert!(session.redo());
        assert_eq!((session.preview(), session.cursor()), (preview.to_owned(), cursor));
    }
    assert!(session.redo());
    assert_eq!(
        (session.preview(), session.cursor()),
        ("abone two threecd".to_owned(), 15)
    );
}

/// Typing that begins a new session unit leaves the units before it as they were: nothing of it, not even an empty
/// splice, goes into the unit before, which the saved session holds (D3079).
#[test]
fn a_new_unit_leaves_the_units_before_it_as_they_were() {
    let mut ana = Replica::new(ANA);
    ana.create(AuthorId(1), 0, insert(None, "abcd"), &AllowAll)
        .expect("an empty replica creates a document");
    let mut session = ana
        .begin_session(AuthorId(1), 0, &Branch::Main, body(), 0..4, 2)
        .expect("nothing holds it");
    session.type_text("xy", 1);
    let before = session.undo.clone();
    session.type_text("zw", 1 + session.pause);
    assert_eq!(session.undo.len(), 2, "after a pause, a unit of its own");
    assert_eq!(session.undo[..1], before[..]);
}

/// A session saved with units on both stacks reads back as the same session (D3079): the units, their splices and the
/// cursors they bring back.
#[test]
fn a_saved_session_with_units_reads_back_the_same() {
    let mut ana = Replica::new(ANA);
    ana.create(AuthorId(1), 0, insert(None, "abcd"), &AllowAll)
        .expect("an empty replica creates a document");
    let mut session = ana
        .begin_session(AuthorId(1), 0, &Branch::Main, body(), 0..4, 2)
        .expect("nothing holds it");
    session.type_text("one two", 1);
    assert!(session.backspace(5));
    assert!(session.undo(), "the delete, onto redo");
    let sealed = crate::storage::seal_in(crate::storage::SESSION_FORMAT, &session);
    let read: Session = crate::storage::unseal_in(crate::storage::SESSION_FORMAT, &sealed).expect("it reads back");
    assert_eq!((read.undo.len(), read.redo.len()), (2, 1));
    assert_eq!(read, session);
}

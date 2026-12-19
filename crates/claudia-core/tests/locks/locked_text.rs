//! The live lock session's text in order (Taiga #1117): what the typing window shows of the session stretch, kept
//! characters by their dot and new ones by their local number (D3120), so that the document host can compare it with
//! what the window holds.

use claudia_core::replication::{Branch, Replica, Session, SessionChar};

use super::{HER, at, body, hello_world};

/// Ana's session on "lo w" of "hello world" (positions 3 to 6), her cursor after "lo".
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn session(ana: &mut Replica) -> Session {
    ana.begin_session(HER, 0, &Branch::Main, body(), 3..7, 2)
        .expect("nothing else holds it")
}

fn kept(ana: &Replica, position: usize) -> SessionChar {
    SessionChar::Dot(at(ana, position))
}

#[test]
fn the_locked_text_names_kept_characters_by_dot_and_new_ones_by_local_number_and_leaves_removed_ones_out() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    session.type_text("ab", 1);
    assert!(session.backspace(1), "\"b\" typed and deleted again");
    assert!(session.delete_forward(1), "the kept space removed");
    assert_eq!(
        session.locked_text().collect::<Vec<_>>(),
        [
            (kept(&ana, 3), 'l'),
            (kept(&ana, 4), 'o'),
            (SessionChar::Local(1), 'a'),
            (kept(&ana, 6), 'w'),
        ]
    );
}

/// The visible characters of the body from position `first` on, `count` of them, with their dots.
fn visible(ana: &Replica, first: usize, count: usize) -> Vec<(SessionChar, char)> {
    let text: Vec<char> = super::text(ana).chars().collect();
    (first..first + count)
        .map(|position| (kept(ana, position), text[position]))
        .collect()
}

/// The host renames the locked text by the names the ending gives (D3120): it is then what the history holds there,
/// so a window shown the locked text needs no other change at the release.
#[test]
fn the_locked_text_renamed_at_the_end_is_what_the_result_makes() {
    let (mut ana, _, _) = hello_world();
    let mut session = session(&mut ana);
    session.type_text("ab", 1);
    assert!(session.undo(), "\"ab\" undone");
    assert!(session.redo(), "and redone, by the same local numbers");
    session.type_text("c", 2);
    assert!(session.delete_forward(2), "the kept space removed");
    let shown: Vec<(SessionChar, char)> = session.locked_text().collect();
    let Ok(Some(ended)) = ana.end_session(&mut session, 10, &claudia_core::replication::AllowAll) else {
        panic!("the session ends");
    };
    let renamed: Vec<(SessionChar, char)> = shown
        .into_iter()
        .map(|(name, character)| match name {
            SessionChar::Local(local) => {
                let (_, dot) = ended
                    .names
                    .iter()
                    .find(|&&(named, _)| named == local)
                    .expect("every new character shown has a dot");
                (SessionChar::Dot(*dot), character)
            }
            kept @ SessionChar::Dot(_) => (kept, character),
        })
        .collect();
    assert_eq!(super::text(&ana), "helloabcworld");
    assert_eq!(renamed, visible(&ana, 3, 6), "\"loabcw\"");
}

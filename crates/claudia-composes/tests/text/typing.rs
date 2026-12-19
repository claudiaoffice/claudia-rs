//! Typing in a text through lock sessions (D3120, D3121): characters typed and deleted inside a session, edits of a
//! paragraph break as steps of their own, and two devices editing at once.

mod apart;
mod at_once;
mod breaks;
mod convergence;
mod failing;
mod failing_sessions;
mod failing_store;
mod limits;
mod lock_entries;
mod lost;
mod model;
mod session_hand_over;
mod sessions;
mod touching;
mod undo;

use claudia_composes::{ReplaceTextCommand, TextTyping, TypingError, TypingOutcome};
use claudia_core::replication::{AllowAll, AuthorId, Branch, Dot, PARAGRAPH_BREAK, Replica, SessionChar};
use claudia_core::storage::Store;

use crate::common::{ANA, FIRST, HER, compose, dot, insert, key, make, with_breaks};

/// The words a session holds on each side of the caret.
const RADIUS: usize = 1;

/// Ana's replica opened again, after a crash.
pub(crate) const REOPENED: claudia_core::replication::OpeningId =
    claudia_core::replication::OpeningId::from_random(0xa12a);

/// "¶hello world¶second line": `FIRST`, then "hello world" as ANA 2–12, the second break ANA 13 and "second line" as
/// ANA 14–24.
pub(crate) const SECOND: Dot = Dot {
    opening: ANA,
    counter: 13,
};

/// Ana's compose holding "¶hello world¶second line" over a store that works but can be told to fail, and Ben's replica
/// of it: the tests of the typing's sessions run on one kind of store, so that one instantiation covers both the paths
/// that work and those that fail.
pub(crate) fn on_failing_store() -> (Replica<failing_store::Failing>, Replica) {
    let (ana, ben) = two_paragraphs();
    (failing::on_failing(&ana), ben)
}

/// Ana's compose holding "¶hello world¶second line", and Ben's replica of it.
pub(crate) fn two_paragraphs() -> (Replica, Replica) {
    let (mut ana, mut ben) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "hello world¶second line")]);
    crate::common::exchange(&mut ana, &mut ben);
    (ana, ben)
}

/// The typing of a device on main, a session holding `RADIUS` words on each side of the caret.
pub(crate) fn typing() -> TextTyping {
    TextTyping::new(Branch::Main, RADIUS)
}

/// What `replica` shows, with `¶` written for a paragraph break.
pub(crate) fn shown<S: Store>(replica: &Replica<S>) -> String {
    let text = replica
        .content()
        .text(&key())
        .map(claudia_core::replication::Sequence::text);
    text.unwrap_or_default().replace(PARAGRAPH_BREAK, "¶")
}

pub(crate) fn kept(counter: u64) -> SessionChar {
    SessionChar::Dot(dot(ANA, counter))
}

/// `text` typed after `after` by `author`, once the characters from `first` to `last` are deleted.
pub(crate) fn command(
    author: AuthorId,
    after: Option<SessionChar>,
    delete: Option<(SessionChar, SessionChar)>,
    text: &str,
) -> ReplaceTextCommand {
    ReplaceTextCommand {
        author,
        sequence: key(),
        after,
        delete,
        text: with_breaks(text),
    }
}

/// Plays `command` at `time` on `replica` through `typing`.
pub(crate) fn replace<S: Store>(
    typing: &mut TextTyping,
    replica: &mut Replica<S>,
    command: &ReplaceTextCommand,
    time: u64,
) -> Result<TypingOutcome, Box<TypingError<S::Error>>> {
    typing.replace_text(replica, command, time, &AllowAll)
}

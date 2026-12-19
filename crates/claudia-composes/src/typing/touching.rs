//! Whether an edit touches the characters the live session holds (D3120; the design skeleton, §2.1 step 4): the device's
//! other window may not edit there, and the claim is the device's own, so the kernel would let it through.

use std::collections::BTreeSet;

use claudia_core::replication::{Dot, Replica, Sequence, Session, SessionChar};
use claudia_core::storage::Store;

use super::{ReplaceTextCommand, TextTyping};

impl TextTyping {
    /// Whether `command`, an edit of the device's other window, touches what the live session holds: a character it
    /// deletes, or the character it puts text after; an `after` that puts no text in touches nothing, as for the
    /// kernel's footprint (D3121). The session holds the character before its stretch and every character from there
    /// to the last of its stretch, deleted ones included (D3068). A local number is the live session's, and so held.
    /// False when no session is live in the text `command` edits.
    pub fn touches_live_session<S: Store>(&self, replica: &mut Replica<S>, command: &ReplaceTextCommand) -> bool {
        let Some(live) = self.live.as_ref().filter(|live| *live.text() == command.sequence) else {
            return false;
        };
        self.read(replica, &command.sequence, |text| {
            let held = held_by(live, text);
            let touches = |character: SessionChar| match character {
                SessionChar::Dot(dot) => held.contains(&dot),
                SessionChar::Local(_) => true,
            };
            let after = !command.text.is_empty() && command.after.is_some_and(touches);
            let removed = command.delete.is_some_and(|(first, last)| match (first, last) {
                (SessionChar::Dot(first), SessionChar::Dot(last)) => {
                    between(text, first, last).any(|dot| held.contains(&dot))
                }
                _ => true,
            });
            after || removed
        })
    }
}

/// The characters `session` holds in `text`: the character before its stretch, if any, and every character from there
/// to the last of its stretch, tombstones included.
fn held_by(session: &Session, text: &Sequence<char>) -> BTreeSet<Dot> {
    let stretch = session.stretch_ids();
    let first = session.before_stretch().or_else(|| stretch.first().copied());
    let last = stretch.last().copied().or(first);
    match first.zip(last) {
        Some((first, last)) => between(text, first, last).collect(),
        None => BTreeSet::new(),
    }
}

/// The dots of `text` from `one` to `other`, both included, whichever stands first, tombstones too; none when either
/// is not in it.
fn between(text: &Sequence<char>, one: Dot, other: Dot) -> impl Iterator<Item = Dot> + '_ {
    let mut inside = false;
    let mut done = !(text.contains(one) && text.contains(other));
    text.elements().map(|element| element.dot).filter(move |&dot| {
        if done {
            return false;
        }
        let end = dot == one || dot == other;
        if end && (inside || one == other) {
            done = true;
            return true;
        }
        inside |= end;
        inside
    })
}

//! A plain-string model of what a device shows, for the convergence property's oracle: its text with the live
//! session's preview in place of the session stretch, and a command applied to it by offsets.

use claudia_composes::{ReplaceTextCommand, TextAnchor};
use claudia_core::replication::{Sequence, Session, SessionChar};

/// What a device shows, with where its live session's stretch stands in it.
pub(crate) struct Shown<'a> {
    text: &'a Sequence<char>,
    session: Option<&'a Session>,
    /// The offsets in `text` where the session stretch starts and ends.
    stretch: (usize, usize),
    /// The characters shown.
    pub(crate) characters: Vec<char>,
}

impl<'a> Shown<'a> {
    /// What `text` shows with `session`'s preview spliced in; `None` when a claim that won hid a step, so that the text
    /// hides a character the session holds or shows one inside its stretch.
    pub(crate) fn of(text: &'a Sequence<char>, session: Option<&'a Session>) -> Option<Self> {
        let visible: Vec<char> = text.text().chars().collect();
        let Some(session) = session else {
            return Some(Self {
                text,
                session,
                stretch: (0, 0),
                characters: visible,
            });
        };
        let ids = session.stretch_ids();
        // A stretch at the head starts at its first character: no claim holds the head, so what another device puts
        // there stands before it (D3121, Taiga #1089).
        let start = match (session.before_stretch(), ids.first()) {
            (Some(dot), _) => TextAnchor::After(dot).offset_in(text)?,
            (None, Some(&first)) => text.position_of(first)?,
            (None, None) => 0,
        };
        let shown_ids = ids.iter().filter(|&&dot| visible_in(text, dot)).count();
        if shown_ids != ids.len() {
            return None;
        }
        let end = ids
            .last()
            .map_or(Some(start), |&last| TextAnchor::After(last).offset_in(text))?;
        // Between its ends the text holds the stretch's characters only, but when a claim that won hides a step and
        // shows again what that step deleted there.
        if end.checked_sub(start) != Some(ids.len()) {
            return None;
        }
        let mut characters = visible[..start].to_vec();
        characters.extend(session.preview().chars());
        characters.extend(&visible[end..]);
        Some(Self {
            text,
            session: Some(session),
            stretch: (start, end),
            characters,
        })
    }

    /// What `command` leaves shown, applied by offsets: the characters from one end of its range to the other go, then
    /// its text goes right after its character, or where the range was if that character was in it. `None` when it
    /// names a character not shown.
    pub(crate) fn after(&self, command: &ReplaceTextCommand) -> Option<String> {
        let mut characters = self.characters.clone();
        let mut caret = self.offset_after(command.after)?;
        if let Some((first, last)) = command.delete {
            let low = self.offset_of(first)?.min(self.offset_of(last)?);
            let high = self.offset_after(Some(first))?.max(self.offset_after(Some(last))?);
            characters.drain(low..high);
            caret = if caret > high {
                caret - (high - low)
            } else {
                caret.min(low)
            };
        }
        characters.splice(caret..caret, command.text.chars());
        Some(characters.into_iter().collect())
    }

    /// The offset right after `character`, or 0 for the head.
    fn offset_after(&self, character: Option<SessionChar>) -> Option<usize> {
        let (start, end) = self.stretch;
        let Some(character) = character else {
            // The head, which a session whose stretch starts there types at the start of its stretch.
            let at_stretch = self.session.is_some_and(|session| session.before_stretch().is_none());
            return Some(if at_stretch { start } else { 0 });
        };
        if let Some(session) = self.session {
            if session.before_stretch().map(SessionChar::Dot) == Some(character) {
                return Some(start);
            }
            if session.contains(character) {
                let mut probe = session.clone();
                probe.move_after(Some(character));
                return Some(start + probe.cursor());
            }
        }
        let SessionChar::Dot(dot) = character else {
            return None;
        };
        let offset = TextAnchor::After(dot).offset_in(self.text)?;
        if !visible_in(self.text, dot) {
            // Where its tombstone stands: right after the visible character before it, or the head.
            return match TextAnchor::at(self.text, offset)? {
                TextAnchor::Start => Some(0),
                TextAnchor::After(visible) => self.offset_after(Some(SessionChar::Dot(visible))),
            };
        }
        let preview = self.session.map_or(0, |session| session.preview().chars().count());
        Some(if offset <= start {
            offset
        } else {
            offset - (end - start) + preview
        })
    }

    /// The offset of `character` itself: right before it if it is shown, where it stands if deleted.
    fn offset_of(&self, character: SessionChar) -> Option<usize> {
        let after = self.offset_after(Some(character))?;
        Some(after - usize::from(self.is_shown(character)))
    }

    /// Whether `character` is shown.
    fn is_shown(&self, character: SessionChar) -> bool {
        match self.session {
            Some(session) if session.contains(character) => {
                let mut probe = session.clone();
                probe.move_after(Some(character));
                probe.caret() == Some(character)
            }
            _ => matches!(character, SessionChar::Dot(dot) if visible_in(self.text, dot)),
        }
    }
}

/// Whether the character `dot` is visible in `text`.
fn visible_in(text: &Sequence<char>, dot: claudia_core::replication::Dot) -> bool {
    text.position_of(dot).and_then(|position| text.id_at(position)) == Some(dot)
}

//! Text anchors: places in a text named by characters, never by offsets, so that they stay where they are while others
//! type (D3123).

use claudia_core::replication::{Dot, Sequence};

/// A place in a text, between two characters, that a view holds: the caret, the ends of a selection, presence, the
/// ends of a lock, and the `after` of a typing command (D3123). It is named by the character before it, never by an
/// offset, so it stays between the same characters while others insert and delete around it, and every replica that
/// holds the same characters puts it at the same offset. What holds an object in text, and what a reference to a
/// heading points at, are not text anchors: they never sit at a tombstone.
///
/// A text anchor sticks to the character before it (D3123): what anyone types right after that character comes after
/// the text anchor. Its character deleted, the text anchor stays where the tombstone stands, between the characters
/// that stood around it, and an undo that brings the character back puts it right after the character again. Nothing
/// is written to keep a text anchor valid: the kernel keeps every tombstone.
///
/// It is protocol 4's text anchor, `after: CharId | null` (D3008, D3122): `null` is [`TextAnchor::Start`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextAnchor {
    /// The start of the text, before its first character, the first paragraph break included. The start of a
    /// paragraph is another place: right after its break.
    Start,
    /// Right after the character, visible or deleted.
    After(Dot),
}

impl TextAnchor {
    /// The text anchor at `offset` in `text`, counted in visible characters, paragraph breaks included: the start of
    /// the text at 0, and right after the visible character before it otherwise. `None` past the end of the text.
    /// Reading the text anchor's offset gives `offset` back.
    #[must_use]
    pub fn at(text: &Sequence<char>, offset: usize) -> Option<Self> {
        match offset.checked_sub(1) {
            None => Some(Self::Start),
            Some(before) => text.id_at(before).map(Self::After),
        }
    }

    /// Where the text anchor is in `text`, as an offset counted in visible characters, paragraph breaks included: how
    /// many of them stand before it. After a deleted character, that is where its tombstone stands. `None` when the
    /// character is not here, as when the text anchor came from a replica that holds a step this one has not received.
    #[must_use]
    pub fn offset_in(self, text: &Sequence<char>) -> Option<usize> {
        match self {
            Self::Start => Some(0),
            Self::After(dot) => {
                let position = text.position_of(dot)?;
                let visible = text.id_at(position) == Some(dot);
                Some(if visible { position + 1 } else { position })
            }
        }
    }
}

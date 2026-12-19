//! The characters of a session's locked text, and how a session names them (D3120).

use serde::{Deserialize, Serialize};

use crate::replication::Dot;

/// A character as a lock session names it (D3120): by its dot, a kept character or the character before the stretch,
/// or by its local number, a character typed in the session, which has no dot until the session ends. The document
/// host makes a provisional id of a local number for the window that typed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionChar {
    /// A character of the history, by its dot.
    Dot(Dot),
    /// A character typed in the session, by its local number: never given twice in the session.
    Local(u64),
}

/// One place in a session's locked text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Slot {
    /// A character that was there when the session began: the others know its id, so it can only be marked removed.
    Kept { id: Dot, character: char, removed: bool },
    /// A character typed in the session: nobody else knows it, so it has no id until the release. Its local number
    /// names it until then (D3120).
    New { local: u64, character: char },
}

impl Slot {
    pub(super) fn is_visible(&self) -> bool {
        !matches!(self, Self::Kept { removed: true, .. })
    }

    /// Whether it is the kept character `id`.
    pub(super) fn names(&self, id: Dot) -> bool {
        matches!(*self, Self::Kept { id: kept, .. } if kept == id)
    }

    /// Whether `character` names it.
    pub(super) fn is(&self, character: SessionChar) -> bool {
        match (self, character) {
            (Self::Kept { id, .. }, SessionChar::Dot(dot)) => *id == dot,
            (Self::New { local, .. }, SessionChar::Local(number)) => *local == number,
            _ => false,
        }
    }

    /// How the session names it.
    pub(super) fn name(&self) -> SessionChar {
        match *self {
            Self::Kept { id, .. } => SessionChar::Dot(id),
            Self::New { local, .. } => SessionChar::Local(local),
        }
    }

    /// Whether `here` keeps it: a new character always, a kept one, removed or not, when `here` accepts its id.
    pub(super) fn kept_by(&self, here: &impl Fn(Dot) -> bool) -> bool {
        match *self {
            Self::Kept { id, .. } => here(id),
            Self::New { .. } => true,
        }
    }

    /// What is left of it once deleted: a kept character marked removed, nothing of a new one.
    pub(super) fn deleted(self) -> Option<Self> {
        match self {
            Self::Kept { id, character, .. } => Some(Self::Kept {
                id,
                character,
                removed: true,
            }),
            Self::New { .. } => None,
        }
    }

    pub(super) fn character(&self) -> char {
        match *self {
            Self::Kept { character, .. } | Self::New { character, .. } => character,
        }
    }
}

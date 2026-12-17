//! Merge primitives (D3022): what a command is lowered into, and what every replica applies.

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use super::{Dot, Key, OpeningId, Payload, Value};

/// Consecutive dots of one opening: the counters from `first` to `last`, both included. Empty when `first` is greater
/// than `last`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DotRange {
    /// The opening the dots belong to.
    pub opening: OpeningId,
    /// The first counter.
    pub first: u64,
    /// The last counter.
    pub last: u64,
}

impl DotRange {
    /// The range of `dot` alone.
    #[must_use]
    pub fn of(dot: Dot) -> Self {
        Self {
            opening: dot.opening,
            first: dot.counter,
            last: dot.counter,
        }
    }

    /// Whether it and `other` share a dot.
    #[must_use]
    pub fn overlaps(self, other: Self) -> bool {
        self.opening == other.opening && self.first.max(other.first) <= self.last.min(other.last)
    }

    /// Its first dot.
    pub(crate) fn first_dot(self) -> Dot {
        Dot {
            opening: self.opening,
            counter: self.first,
        }
    }

    /// Its last dot.
    pub(crate) fn last_dot(self) -> Dot {
        Dot {
            opening: self.opening,
            counter: self.last,
        }
    }
}

/// One change to a sequence or a register, in terms every replica merges alike, whatever arrived before it. Each
/// names what it changes by a [`Key`]; whether that is a sequence or a register is the primitive's kind (D3046).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Primitive {
    /// Insert `text` into the text `sequence` right after the character `after`, or at the start when it is `None`.
    /// The characters are named by the step's dots, in order: the first insert of a step takes its id and the dots
    /// after it, the next insert the dots after those.
    Insert {
        /// The text inserted into.
        sequence: Key,
        /// The character the text goes after.
        after: Option<Dot>,
        /// The characters inserted; a [`PARAGRAPH_BREAK`](super::PARAGRAPH_BREAK) among them starts a paragraph.
        text: String,
    },
    /// Insert `count` new ids, such as rows or columns of a table, into the id list `sequence` right after the id
    /// `after`, or at the start. They take the step's dots as an insert of characters does.
    InsertIds {
        /// The id list inserted into.
        sequence: Key,
        /// The id the new ones go after.
        after: Option<Dot>,
        /// How many ids are inserted.
        count: u32,
    },
    /// Delete the characters of these ranges from the text `sequence`: they stay as tombstones, which undo can revive,
    /// so deleting characters never crosses anyone's work (D3034). A delete uses no dot; the step's id names it.
    Delete {
        /// The text deleted from.
        sequence: Key,
        /// The characters deleted.
        ranges: Vec<DotRange>,
    },
    /// Delete the ids of these ranges, such as rows, from the id list `sequence`: they stay as tombstones, as
    /// characters do, but this removes the things they name, and so can cross someone's work on them (D3036).
    DeleteIds {
        /// The id list deleted from.
        sequence: Key,
        /// The ids deleted.
        ranges: Vec<DotRange>,
    },
    /// Set the register `register` to `value`, or clear it, replacing the sets of it that the author saw standing
    /// (D3048). A set uses no dot; the step's id names it.
    Set {
        /// The register set.
        register: Key,
        /// The new value; `None` clears the register.
        value: Option<Value>,
        /// The ids of the steps whose sets of this register stood when the step was made.
        replaces: Vec<Dot>,
    },
    /// Revive the characters of these ranges in the text `sequence` from the delete of step `of`, which an undo
    /// reverses (D3031): a character is visible again when every delete of it is revived. A revive uses no dot.
    Revive {
        /// The text revived in.
        sequence: Key,
        /// The characters the delete deleted.
        ranges: Vec<DotRange>,
        /// The step whose delete is revived.
        of: Dot,
    },
    /// Revive the ids of these ranges in the id list `sequence` from the delete of step `of`, as [`Primitive::Revive`]
    /// does for characters: an undo of removing rows brings them back with their ids.
    ReviveIds {
        /// The id list revived in.
        sequence: Key,
        /// The ids the delete deleted.
        ranges: Vec<DotRange>,
        /// The step whose delete is revived.
        of: Dot,
    },
}

/// The payload of a step in M1: the merge primitives its command was lowered into, applied in order. The command
/// itself joins them when the shared domain brings commands (M3).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Primitives(pub Vec<Primitive>);

impl Payload for Primitives {
    /// One dot per inserted character or id, and at least the step's id: a step that inserts nothing uses one.
    fn span(&self) -> NonZeroU32 {
        let inserted = self.0.iter().fold(0_u32, |inserted, primitive| {
            inserted.saturating_add(match primitive {
                Primitive::Insert { text, .. } => u32::try_from(text.chars().count()).unwrap_or(u32::MAX),
                Primitive::InsertIds { count, .. } => *count,
                Primitive::Delete { .. }
                | Primitive::DeleteIds { .. }
                | Primitive::Revive { .. }
                | Primitive::ReviveIds { .. }
                | Primitive::Set { .. } => 0,
            })
        });
        NonZeroU32::new(inserted).unwrap_or(NonZeroU32::MIN)
    }
}

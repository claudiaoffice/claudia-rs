//! Merge primitives (D3022): what a command is lowered into, and what every replica applies.

use std::num::NonZeroU32;

use super::{DeviceId, Dot, Payload};

/// Consecutive dots of one device: the counters from `first` to `last`, both included. Empty when `first` is greater
/// than `last`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DotRange {
    /// The device the dots belong to.
    pub device: DeviceId,
    /// The first counter.
    pub first: u64,
    /// The last counter.
    pub last: u64,
}

/// One change to the text, in terms every replica merges alike, whatever arrived before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Primitive {
    /// Insert `text` right after the character `after`, or at the start when it is `None`. The characters are named
    /// by the step's dots, in order: the first insert of a step takes its id and the dots after it, the next insert
    /// the dots after those.
    Insert {
        /// The character the text goes after.
        after: Option<Dot>,
        /// The characters inserted; a [`PARAGRAPH_MARKER`](super::PARAGRAPH_MARKER) among them starts a paragraph.
        text: String,
    },
    /// Delete the characters of these ranges: they stay as tombstones. A delete uses no dot; the step's id names it.
    Delete(Vec<DotRange>),
}

/// The payload of a step in M1: the merge primitives its command was lowered into, applied in order. The command
/// itself joins them when the shared domain brings commands (M3).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Primitives(pub Vec<Primitive>);

impl Payload for Primitives {
    /// One dot per inserted character, and at least the step's id: a step that inserts nothing uses one.
    fn span(&self) -> NonZeroU32 {
        let inserted: usize = self
            .0
            .iter()
            .map(|primitive| match primitive {
                Primitive::Insert { text, .. } => text.chars().count(),
                Primitive::Delete(_) => 0,
            })
            .sum();
        NonZeroU32::new(u32::try_from(inserted).unwrap_or(u32::MAX)).unwrap_or(NonZeroU32::MIN)
    }
}

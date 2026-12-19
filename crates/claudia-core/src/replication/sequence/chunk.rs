//! Step chunks: the items of one step, characters or ids, that stand together in a sequence.

use std::collections::BTreeMap;

use crate::replication::{Dot, OpeningId};

/// The items one step inserted with consecutive dots, characters or ids, standing next to each other in the sequence,
/// all with the same deletes. A step's insert starts as one step chunk and is split when typed into or partly deleted.
/// Every item of a step chunk has the step's Lamport timestamp (D3043).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct StepChunk<T> {
    /// The dot of the first character; the n-th character has the counter after it n times.
    pub(super) first: Dot,
    /// The Lamport timestamp of the step that inserted the step chunk.
    pub(super) lamport: u64,
    /// The characters (or ids, which are only their dots), one element each, so that the step chunk can be cut
    /// anywhere.
    pub(super) items: Vec<T>,
    /// The deletes of its characters: while one of them is not undone, the step chunk is a tombstone, kept so that what
    /// is keyed to it keeps its place.
    pub(super) deletes: Deletes,
}

impl<T> StepChunk<T> {
    /// How many characters the step chunk has, tombstones counted.
    pub(super) fn len(&self) -> usize {
        self.items.len()
    }

    /// How many of its characters are visible: all or none.
    pub(super) fn visible_len(&self) -> usize {
        if self.deletes.hide() { 0 } else { self.len() }
    }

    /// The counter of its last character.
    pub(super) fn last_counter(&self) -> u64 {
        self.first.counter + (as_counter(self.len()) - 1)
    }

    /// The dot of the character at `offset`.
    pub(super) fn dot_at(&self, offset: usize) -> Dot {
        Dot {
            opening: self.first.opening,
            counter: self.first.counter + as_counter(offset),
        }
    }

    /// Where the step chunk stands among step chunks inserted at one place: the greater key goes first (D3033).
    pub(super) fn key(&self) -> (u64, OpeningId) {
        (self.lamport, self.first.opening)
    }

    /// Whether `next` simply continues this step chunk, so that the two can be one: the same step, the next dots, the
    /// same state.
    pub(super) fn is_continued_by(&self, next: &Self) -> bool {
        self.first.opening == next.first.opening
            && self.last_counter().checked_add(1) == Some(next.first.counter)
            && self.lamport == next.lamport
            && self.deletes == next.deletes
    }

    /// Cuts the step chunk at `offset`: it keeps the characters before it, and the rest is returned.
    pub(super) fn split_off(&mut self, offset: usize) -> Self {
        Self {
            first: self.dot_at(offset),
            lamport: self.lamport,
            items: self.items.split_off(offset),
            deletes: self.deletes.clone(),
        }
    }
}

/// The deletes of a character (D3031): the id of each step that deleted it, and whether an undo revived it since.
/// The character is visible only when every delete of it is revived. Each delete and each revive only ever adds to
/// what is known, so the deletes are the same in whatever order they came, even a revive before its delete.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Deletes(BTreeMap<Dot, bool>);

impl Deletes {
    /// Whether they hide the character: whether one of them is not revived.
    pub(super) fn hide(&self) -> bool {
        self.0.values().any(|&revived| !revived)
    }

    /// Takes in the delete of step `by`. Returns whether that changed them.
    pub(super) fn delete(&mut self, by: Dot) -> bool {
        if self.0.contains_key(&by) {
            return false;
        }
        self.0.insert(by, false);
        true
    }

    /// Takes in the revive of the delete of step `of`. Returns whether that changed them.
    pub(super) fn revive(&mut self, of: Dot) -> bool {
        self.0.insert(of, true) != Some(true)
    }
}

/// A number of characters as a number of counters.
pub(super) fn as_counter(characters: usize) -> u64 {
    u64::try_from(characters).unwrap_or(u64::MAX)
}

/// A number of counters, smaller than a step chunk's length, as a number of characters.
pub(super) fn as_offset(counters: u64) -> usize {
    usize::try_from(counters).unwrap_or(usize::MAX)
}

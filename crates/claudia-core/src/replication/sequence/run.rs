//! Runs: characters of one step that stand together in a sequence.

use crate::replication::{DeviceId, Dot};

/// Characters inserted by one step with consecutive dots, standing next to each other in the sequence, all deleted or
/// none. A step's insert starts as one run and is split when typed into or partly deleted. Every character of a run
/// has the step's Lamport timestamp (D3043).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Run<T> {
    /// The dot of the first character; the n-th character has the counter after it n times.
    pub(super) first: Dot,
    /// The Lamport timestamp of the step that inserted the run.
    pub(super) lamport: u64,
    /// The characters (or ids, which are only their dots), one element each, so that the run can be cut anywhere.
    pub(super) items: Vec<T>,
    /// Whether the run is a tombstone: deleted, kept so that what is keyed to it keeps its place.
    pub(super) deleted: bool,
}

impl<T> Run<T> {
    /// How many characters the run has, tombstones counted.
    pub(super) fn len(&self) -> usize {
        self.items.len()
    }

    /// How many of its characters are visible: all or none.
    pub(super) fn visible_len(&self) -> usize {
        if self.deleted { 0 } else { self.len() }
    }

    /// The counter of its last character.
    pub(super) fn last_counter(&self) -> u64 {
        self.first.counter + (as_counter(self.len()) - 1)
    }

    /// The dot of the character at `offset`.
    pub(super) fn dot_at(&self, offset: usize) -> Dot {
        Dot {
            device: self.first.device,
            counter: self.first.counter + as_counter(offset),
        }
    }

    /// Where the run stands among runs inserted at one place: the greater key goes first (D3033).
    pub(super) fn key(&self) -> (u64, DeviceId) {
        (self.lamport, self.first.device)
    }

    /// Whether `next` simply continues this run, so that the two can be one: the same step, the next dots, the same
    /// state.
    pub(super) fn is_continued_by(&self, next: &Self) -> bool {
        self.first.device == next.first.device
            && self.last_counter().checked_add(1) == Some(next.first.counter)
            && self.lamport == next.lamport
            && self.deleted == next.deleted
    }

    /// Cuts the run at `offset`: it keeps the characters before it, and the rest is returned.
    pub(super) fn split_off(&mut self, offset: usize) -> Self {
        Self {
            first: self.dot_at(offset),
            lamport: self.lamport,
            items: self.items.split_off(offset),
            deleted: self.deleted,
        }
    }
}

/// A number of characters as a number of counters.
pub(super) fn as_counter(characters: usize) -> u64 {
    u64::try_from(characters).unwrap_or(u64::MAX)
}

/// A number of counters, smaller than a run's length, as a number of characters.
pub(super) fn as_offset(counters: u64) -> usize {
    usize::try_from(counters).unwrap_or(usize::MAX)
}

//! Sequences (P2P design, decisions 8–10): texts whose characters, and id lists whose ids, are named by dots, never
//! by position.

mod run;
mod tree;

use run::{Deletes, Run, as_counter, as_offset};
use tree::{RunAt, RunTree};

use super::{DeviceId, Dot, DotRange};

/// The character that is a paragraph marker (P2P design, decision 9): U+2029, PARAGRAPH SEPARATOR. A paragraph is
/// its marker and the characters after it up to the next marker; the marker's dot is the paragraph's id. Enter
/// inserts a marker and joining two paragraphs deletes one. A deleted marker stays as a tombstone, so what is keyed
/// to it is kept (D3034).
pub const PARAGRAPH_MARKER: char = '\u{2029}';

/// The elements of one sequence, every one named by the dot of the step that inserted it, in an order every replica
/// agrees on: the characters of a text (`Sequence<char>`), or the ids of an id list such as a table's rows
/// (`Sequence<()>`, whose elements are only their dots). A deleted element stays as an invisible tombstone, so that
/// inserts after it still have their place; its dot is never used again. A tombstone knows the steps that deleted it,
/// and an undo of one of them revives it from that delete: it is visible again when every delete of it is revived
/// (D3031). Below, "character" stands for either.
///
/// The characters are kept as runs, the characters of one step that stand together, in a tree that finds a
/// character's position from its dot and a dot from its position in one step per level (P2P design, decision 10).
/// Two sequences are equal when they hold the same characters, tombstones and their deletes included, in the same
/// order, however they are cut into runs.
#[derive(Debug, Clone)]
pub struct Sequence<T> {
    tree: RunTree<T>,
}

impl<T> Default for Sequence<T> {
    fn default() -> Self {
        Self {
            tree: RunTree::default(),
        }
    }
}

impl Sequence<char> {
    /// The visible characters, in order.
    #[must_use]
    pub fn text(&self) -> String {
        self.runs()
            .filter(|run| !run.deletes.hide())
            .flat_map(|run| run.items.iter())
            .collect()
    }
}

impl<T: Clone> Sequence<T> {
    /// How many characters are visible.
    #[must_use]
    pub fn len(&self) -> usize {
        self.tree.visible_len()
    }

    /// Whether no character is visible.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether the character `dot` is here, visible or a tombstone.
    #[must_use]
    pub fn contains(&self, dot: Dot) -> bool {
        self.tree.locate(dot).is_some()
    }

    /// The dot of the visible character at `position`, counted from 0.
    #[must_use]
    pub fn id_at(&self, position: usize) -> Option<Dot> {
        let (at, offset) = self.tree.nth_visible(position)?;
        Some(self.tree.run(at).dot_at(offset))
    }

    /// How many visible characters come before the character `dot`: its position if it is visible, where it would be
    /// if it is a tombstone.
    #[must_use]
    pub fn position_of(&self, dot: Dot) -> Option<usize> {
        let (at, offset) = self.tree.locate(dot)?;
        Some(self.tree.visible_before(at, offset))
    }

    /// Inserts `text` right after the character `after`, or at the start, as one run whose characters are named
    /// `first` and the dots after it, ordered among other inserts at that place by `lamport` (D3033). Changes nothing
    /// when `after` is not here, when `text` is empty, or when one of the dots is here already.
    pub(crate) fn insert(&mut self, after: Option<Dot>, first: Dot, lamport: u64, items: &[T]) {
        if items.is_empty() {
            return;
        }
        let Some(last) = first.counter.checked_add(as_counter(items.len()) - 1) else {
            return;
        };
        if self.uses_any(first, last) {
            return;
        }
        let start = match after {
            None => self.tree.first_run().map(|at| (at, 0)),
            Some(anchor) => match self.tree.locate(anchor) {
                Some((at, offset)) => self.after(at, offset),
                None => return,
            },
        };
        let place = self.skip_inserted_later(start, (lamport, first.device));
        let (leaf, index) = self.slot(place);
        let run = Run {
            first,
            lamport,
            items: items.to_vec(),
            deletes: Deletes::default(),
        };
        let at = self.tree.insert_run(leaf, index, run).at(index);
        self.tree.join_neighbours(at);
    }

    /// Takes in the delete of step `by` of every character of `range` that is here: each becomes a tombstone, if it is
    /// not one already, until every delete of it is revived. Deleting one twice changes nothing.
    pub(crate) fn delete(&mut self, range: DotRange, by: Dot) {
        self.change(range, |deletes| deletes.delete(by));
    }

    /// Takes in the revive of the delete of step `of` of every character of `range` that is here (D3031): a character
    /// whose every delete is revived is visible again. Reviving one twice changes nothing.
    pub(crate) fn revive(&mut self, range: DotRange, of: Dot) {
        self.change(range, |deletes| deletes.revive(of));
    }

    /// Changes the deletes of every character of `range` that is here by `change`, which returns whether it changed
    /// them.
    fn change(&mut self, range: DotRange, change: impl Fn(&mut Deletes) -> bool) {
        let mut counter = range.first;
        while counter <= range.last {
            let dot = Dot {
                device: range.device,
                counter,
            };
            let Some((at, offset)) = self.tree.locate(dot) else {
                match self.tree.first_after(dot) {
                    Some(next) if next.device == range.device => counter = next.counter,
                    _ => return,
                }
                continue;
            };
            let end = self.tree.run(at).last_counter().min(range.last);
            self.change_in_run(at, offset, as_offset(end - counter) + 1, &change);
            let Some(next) = end.checked_add(1) else { return };
            counter = next;
        }
    }

    /// Whether a character with a dot of `first`'s device from `first` to `last` is here.
    fn uses_any(&self, first: Dot, last: u64) -> bool {
        self.contains(first)
            || self
                .tree
                .first_after(first)
                .is_some_and(|next| next.device == first.device && next.counter <= last)
    }

    /// The character right after the one at `offset` of the run at `at`.
    fn after(&self, at: RunAt, offset: usize) -> Option<(RunAt, usize)> {
        if offset + 1 < self.tree.run(at).len() {
            return Some((at, offset + 1));
        }
        self.tree.next_run(at).map(|next| (next, 0))
    }

    /// From `place` on, skips the runs that stand before an insert with `key` at that place: the runs inserted at the
    /// same place with a greater key, and what was inserted after them (D3033, RGA). Every character of a run has
    /// one key, so a run is skipped whole.
    fn skip_inserted_later(&self, mut place: Option<(RunAt, usize)>, key: (u64, DeviceId)) -> Option<(RunAt, usize)> {
        while let Some((at, _)) = place {
            if self.tree.run(at).key() <= key {
                break;
            }
            place = self.tree.next_run(at).map(|next| (next, 0));
        }
        place
    }

    /// The leaf and index where a run inserted in front of `place` goes, `None` being the end.
    fn slot(&mut self, place: Option<(RunAt, usize)>) -> RunAt {
        match place {
            None => {
                let leaf = self.tree.last_leaf();
                (leaf, self.tree.leaf_len(leaf))
            }
            Some((at, 0)) => at,
            Some((at, offset)) => self.tree.split_run(at, offset).1,
        }
    }

    /// Changes the deletes of `count` characters of the run at `at`, from `offset` on, by `change`.
    fn change_in_run(&mut self, mut at: RunAt, offset: usize, count: usize, change: impl Fn(&mut Deletes) -> bool) {
        let mut deletes = self.tree.run(at).deletes.clone();
        if !change(&mut deletes) {
            return;
        }
        if offset > 0 {
            at = self.tree.split_run(at, offset).1;
        }
        if self.tree.run(at).len() > count {
            at = self.tree.split_run(at, count).0;
        }
        self.tree.set_deletes(at, deletes);
        self.tree.join_neighbours(at);
    }

    /// The dots of every element from `first` to `last`, both included, tombstones too, in order; none when `first`
    /// is not here or `last` does not follow it. Linear in the sequence.
    pub(crate) fn dots_between(&self, first: Dot, last: Dot) -> Vec<Dot> {
        let mut dots = Vec::new();
        let mut inside = false;
        for (dot, _, _) in self.elements() {
            inside |= dot == first;
            if inside {
                dots.push(dot);
                if dot == last {
                    return dots;
                }
            }
        }
        Vec::new()
    }

    /// Every element with its dot and its deletes, tombstones included, in order.
    fn elements(&self) -> impl Iterator<Item = (Dot, &T, &Deletes)> {
        self.runs().flat_map(|run| {
            run.items
                .iter()
                .enumerate()
                .map(move |(offset, item)| (run.dot_at(offset), item, &run.deletes))
        })
    }
}

impl<T> Sequence<T> {
    fn runs(&self) -> impl Iterator<Item = &Run<T>> {
        std::iter::successors(self.tree.first_run(), |&at| self.tree.next_run(at)).map(|at| self.tree.run(at))
    }
}

impl<T: Clone + PartialEq> PartialEq for Sequence<T> {
    fn eq(&self, other: &Self) -> bool {
        self.elements().eq(other.elements())
    }
}

impl<T: Clone + Eq> Eq for Sequence<T> {}

#[cfg(test)]
mod tests;

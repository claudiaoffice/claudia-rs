//! Sequences (P2P design, decisions 8–10): texts whose characters, and id lists whose ids, are named by dots, never
//! by position.

mod chunk;
mod tree;

use chunk::{Deletes, StepChunk, as_counter, as_offset};
use tree::{StepChunkAt, StepChunkTree};

use super::{Dot, DotRange, OpeningId};

/// The character that is a paragraph break (P2P design, decision 9): U+2029, PARAGRAPH SEPARATOR. A paragraph is
/// its break and the characters after it up to the next break; the break's dot is the paragraph's id. Enter
/// inserts a break and joining two paragraphs deletes one. A deleted break stays as a tombstone, so what is keyed
/// to it is kept (D3034).
pub const PARAGRAPH_BREAK: char = '\u{2029}';

/// One element of a sequence, as [`Sequence::elements`] reads it: a character of a text, or an id of an id list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SequenceElement<'a, T> {
    /// The element's id: the dot it was inserted with.
    pub dot: Dot,
    /// The character (`()` for an id list).
    pub value: &'a T,
    /// Whether it is visible: false for a tombstone.
    visible: bool,
}

impl<T> SequenceElement<'_, T> {
    /// Whether the element is visible, rather than a tombstone: every delete of it is revived, or there was none.
    #[must_use]
    pub fn is_visible(&self) -> bool {
        self.visible
    }
}

/// The elements of one sequence, every one named by the dot of the step that inserted it, in an order every replica
/// agrees on: the characters of a text (`Sequence<char>`), or the ids of an id list such as a table's rows
/// (`Sequence<()>`, whose elements are only their dots). A deleted element stays as an invisible tombstone, so that
/// inserts after it still have their place; its dot is never used again. A tombstone knows the steps that deleted it,
/// and an undo of one of them revives it from that delete: it is visible again when every delete of it is revived
/// (D3031). Below, "character" stands for either.
///
/// The characters are kept as step chunks, the characters of one step that stand together, in a tree that finds a
/// character's position from its dot and a dot from its position in one step per level (P2P design, decision 10).
/// Two sequences are equal when they hold the same characters, tombstones and their deletes included, in the same
/// order, however they are cut into step chunks.
#[derive(Debug, Clone)]
pub struct Sequence<T> {
    tree: StepChunkTree<T>,
}

impl<T> Default for Sequence<T> {
    fn default() -> Self {
        Self {
            tree: StepChunkTree::default(),
        }
    }
}

impl Sequence<char> {
    /// The visible characters, in order.
    #[must_use]
    pub fn text(&self) -> String {
        self.step_chunks()
            .filter(|chunk| !chunk.deletes.hide())
            .flat_map(|chunk| chunk.items.iter())
            .collect()
    }

    /// The character named `dot`, visible or a tombstone; `None` when it is not here. What a step deleted can so still
    /// be told by the dots it names.
    #[must_use]
    pub fn character(&self, dot: Dot) -> Option<char> {
        let (at, offset) = self.tree.locate(dot)?;
        self.tree.step_chunk(at).items.get(offset).copied()
    }

    /// The paragraph the character `dot` belongs to, named by its break (D3045): the nearest visible paragraph break
    /// at or before it, so a deleted character belongs to the paragraph where it stands. The same on every replica
    /// that holds the same characters (D3073):
    ///
    /// - a character before the first visible break belongs to the first visible break's paragraph;
    /// - in a text where no break is visible, every character belongs to the first break of the sequence, a
    ///   tombstone, so that the paragraph keeps its id and what hangs on it.
    ///
    /// `None` when `dot` is not here or the text never held a break. A walk through the sequence.
    #[must_use]
    pub fn paragraph_of(&self, dot: Dot) -> Option<Dot> {
        let mut before = None;
        for (id, &item, deletes) in self.entries() {
            if item == PARAGRAPH_BREAK && !deletes.hide() {
                before = Some(id);
            }
            if id == dot {
                return before
                    .or_else(|| self.breaks().find(|&(_, visible)| visible).map(|(id, _)| id))
                    .or_else(|| self.breaks().next().map(|(id, _)| id));
            }
        }
        None
    }

    /// Every paragraph break, tombstones included, in order, with whether it is visible.
    fn breaks(&self) -> impl Iterator<Item = (Dot, bool)> {
        self.entries()
            .filter(|&(_, &item, _)| item == PARAGRAPH_BREAK)
            .map(|(id, _, deletes)| (id, !deletes.hide()))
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

    /// The first dot of `range` that is not here, tombstones counting as here; `None` when every one is. A step
    /// chunk at a time, so a long range costs no more than the step chunks it spans.
    pub(crate) fn first_missing(&self, range: DotRange) -> Option<Dot> {
        let mut counter = range.first;
        while counter <= range.last {
            let dot = Dot {
                opening: range.opening,
                counter,
            };
            let Some((at, _)) = self.tree.locate(dot) else {
                return Some(dot);
            };
            counter = self.tree.step_chunk(at).last_counter().checked_add(1)?;
        }
        None
    }

    /// The dot of the visible character at `position`, counted from 0.
    #[must_use]
    pub fn id_at(&self, position: usize) -> Option<Dot> {
        let (at, offset) = self.tree.nth_visible(position)?;
        Some(self.tree.step_chunk(at).dot_at(offset))
    }

    /// How many visible characters come before the character `dot`: its position if it is visible, where it would be
    /// if it is a tombstone.
    #[must_use]
    pub fn position_of(&self, dot: Dot) -> Option<usize> {
        let (at, offset) = self.tree.locate(dot)?;
        Some(self.tree.visible_before(at, offset))
    }

    /// Inserts `text` right after the character `after`, or at the start, as one step chunk whose characters are named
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
            None => self.tree.first_step_chunk().map(|at| (at, 0)),
            Some(anchor) => match self.tree.locate(anchor) {
                Some((at, offset)) => self.after(at, offset),
                None => return,
            },
        };
        let place = self.skip_inserted_later(start, (lamport, first.opening));
        let (leaf, index) = self.slot(place);
        let chunk = StepChunk {
            first,
            lamport,
            items: items.to_vec(),
            deletes: Deletes::default(),
        };
        let at = self.tree.insert_step_chunk(leaf, index, chunk).at(index);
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
                opening: range.opening,
                counter,
            };
            let Some((at, offset)) = self.tree.locate(dot) else {
                match self.tree.first_after(dot) {
                    Some(next) if next.opening == range.opening => counter = next.counter,
                    _ => return,
                }
                continue;
            };
            let end = self.tree.step_chunk(at).last_counter().min(range.last);
            self.change_in_step_chunk(at, offset, as_offset(end - counter) + 1, &change);
            let Some(next) = end.checked_add(1) else { return };
            counter = next;
        }
    }

    /// Whether a character with a dot of `first`'s opening from `first` to `last` is here.
    fn uses_any(&self, first: Dot, last: u64) -> bool {
        self.contains(first)
            || self
                .tree
                .first_after(first)
                .is_some_and(|next| next.opening == first.opening && next.counter <= last)
    }

    /// The character right after the one at `offset` of the step chunk at `at`.
    fn after(&self, at: StepChunkAt, offset: usize) -> Option<(StepChunkAt, usize)> {
        if offset + 1 < self.tree.step_chunk(at).len() {
            return Some((at, offset + 1));
        }
        self.tree.next_step_chunk(at).map(|next| (next, 0))
    }

    /// From `place` on, skips the step chunks that stand before an insert with `key` at that place: the step chunks
    /// inserted at the same place with a greater key, and what was inserted after them (D3033, RGA). Every character of
    /// a step chunk has one key, so a step chunk is skipped whole.
    fn skip_inserted_later(
        &self,
        mut place: Option<(StepChunkAt, usize)>,
        key: (u64, OpeningId),
    ) -> Option<(StepChunkAt, usize)> {
        while let Some((at, _)) = place {
            if self.tree.step_chunk(at).key() <= key {
                break;
            }
            place = self.tree.next_step_chunk(at).map(|next| (next, 0));
        }
        place
    }

    /// The leaf and index where a step chunk inserted in front of `place` goes, `None` being the end.
    fn slot(&mut self, place: Option<(StepChunkAt, usize)>) -> StepChunkAt {
        match place {
            None => {
                let leaf = self.tree.last_leaf();
                (leaf, self.tree.leaf_len(leaf))
            }
            Some((at, 0)) => at,
            Some((at, offset)) => self.tree.split_step_chunk(at, offset).1,
        }
    }

    /// Changes the deletes of `count` characters of the step chunk at `at`, from `offset` on, by `change`.
    fn change_in_step_chunk(
        &mut self,
        mut at: StepChunkAt,
        offset: usize,
        count: usize,
        change: impl Fn(&mut Deletes) -> bool,
    ) {
        let mut deletes = self.tree.step_chunk(at).deletes.clone();
        if !change(&mut deletes) {
            return;
        }
        if offset > 0 {
            at = self.tree.split_step_chunk(at, offset).1;
        }
        if self.tree.step_chunk(at).len() > count {
            at = self.tree.split_step_chunk(at, count).0;
        }
        self.tree.set_deletes(at, deletes);
        self.tree.join_neighbours(at);
    }

    /// The dots of every element from `first` to `last`, both included, tombstones too, in order; none when `first`
    /// is not here or `last` does not follow it. Linear in the sequence.
    pub(crate) fn dots_between(&self, first: Dot, last: Dot) -> Vec<Dot> {
        let mut dots = Vec::new();
        let mut inside = false;
        for (dot, _, _) in self.entries() {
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

    /// Every element, tombstones included, in order, each with its dot and whether it is visible. A reader needs the
    /// tombstones to name what keeps a deleted element's id, such as a paragraph named by a deleted break (D3073). A
    /// walk through the sequence.
    pub fn elements(&self) -> impl Iterator<Item = SequenceElement<'_, T>> {
        self.entries().map(|(dot, value, deletes)| SequenceElement {
            dot,
            value,
            visible: !deletes.hide(),
        })
    }

    /// Every element with its dot and its deletes, tombstones included, in order.
    fn entries(&self) -> impl Iterator<Item = (Dot, &T, &Deletes)> {
        self.step_chunks().flat_map(|chunk| {
            chunk
                .items
                .iter()
                .enumerate()
                .map(move |(offset, item)| (chunk.dot_at(offset), item, &chunk.deletes))
        })
    }
}

impl<T> Sequence<T> {
    fn step_chunks(&self) -> impl Iterator<Item = &StepChunk<T>> {
        std::iter::successors(self.tree.first_step_chunk(), |&at| self.tree.next_step_chunk(at))
            .map(|at| self.tree.step_chunk(at))
    }
}

impl<T: Clone + PartialEq> PartialEq for Sequence<T> {
    fn eq(&self, other: &Self) -> bool {
        self.entries().eq(other.entries())
    }
}

impl<T: Clone + Eq> Eq for Sequence<T> {}

#[cfg(test)]
mod tests;

//! # The id list: the heart of the spike
//!
//! A text is a list of characters. Ordinary editors address a character by its *index*
//! ("the 12th character"). Indexes shift whenever someone inserts or deletes in front of
//! them, so two people editing at the same time end up talking about different characters.
//!
//! Weidner's idea (the paper behind the Articulated library) is to give every character a
//! permanent, unique **id** and to address it only by that id:
//!
//! * "insert this text right after the character with id X"
//! * "delete the character with id X"
//!
//! A deleted character is not removed from the list. It stays as an invisible **tombstone**,
//! so that "after X" still has a well-defined place even when X itself is gone.
//!
//! ## Runs (new in version 2)
//!
//! Storing one entry per character is wasteful: when you type "hello", the five ids are
//! `a:1, a:2, a:3, a:4, a:5`, the same device with counters one after the other. So the list
//! stores **runs** instead: one entry "device a, counters 1 to 5, text 'hello'". A single
//! character is still addressable: `a:3` is "the run of device a that covers counter 3, at
//! offset 2". This is exactly how Articulated stores its list (it calls the device id a
//! "bunch id").
//!
//! A run is split when something has to happen in its middle:
//!
//! * someone types into the middle of "hello": `[a:1-2 "he"] [b:1 "X"] [a:3-5 "llo"]`;
//! * someone deletes the "e": `[a:1 "h"] [a:2 "e", deleted] [a:3-5 "llo"]`.
//!
//! And neighbouring runs are merged again whenever one simply continues the other.
//!
//! Each character also carries a Lamport timestamp (see `replica.rs`). A run stores only the
//! first one; the others are `first + offset`. So a run can only grow while the timestamps
//! stay consecutive, which they do while you type and nobody else's op arrives in between.
//!
//! ## Where the runs live (new in version 3)
//!
//! The runs are kept in a B+ tree (`tree.rs`) whose nodes count the characters below them.
//! This file asks the tree "where is id X?", "how many visible characters come before
//! it?" and "which is visible character number 500?", and each answer takes one step per
//! level of the tree instead of one step per run. Version 2 kept them in a plain `Vec`.

use serde::{Deserialize, Serialize};

use crate::tree::{RunAt, RunTree};

/// The permanent name of one character: device id + counter.
///
/// `#[derive(...)]` asks the compiler to write some standard code for us:
/// * `Clone` lets us copy the value with `.clone()` (a `String` inside cannot be copied
///   implicitly in Rust, so we must ask for copies explicitly);
/// * `Debug` lets us print it with `{:?}` while debugging;
/// * `PartialEq, Eq, Hash` let us compare ids and use them as keys in a `HashMap`;
/// * `Serialize, Deserialize` (from serde) let us send it over the network as JSON.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ElementId {
    /// A short random id of the device (the running program) that created the character.
    pub replica: String,
    /// The how-many-th counter of that device this was: 1, 2, 3, ...
    pub counter: u64,
}

/// A range of ids of one device: counters `start`, `start + 1`, ... (`count` of them).
/// A delete op names what it deletes as a list of such ranges, which is much shorter than
/// a list of single ids when a whole word goes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdRange {
    pub replica: String,
    pub start: u64,
    pub count: u64,
}

impl IdRange {
    /// The last counter in the range.
    pub fn last(&self) -> u64 {
        self.start + self.count - 1
    }

    /// Every id in the range, one by one.
    pub fn ids(&self) -> impl Iterator<Item = ElementId> + '_ {
        (self.start..self.start + self.count).map(|counter| ElementId {
            replica: self.replica.clone(),
            counter,
        })
    }

    /// Pack a list of ids into as few ranges as possible: sort them, then join neighbours.
    pub fn pack(mut ids: Vec<ElementId>) -> Vec<IdRange> {
        ids.sort_by(|a, b| (&a.replica, a.counter).cmp(&(&b.replica, b.counter)));
        ids.dedup();
        let mut ranges: Vec<IdRange> = Vec::new();
        for id in ids {
            // `last_mut()` gives a mutable reference to the last range, if there is one.
            match ranges.last_mut() {
                Some(r) if r.replica == id.replica && r.start + r.count == id.counter => {
                    r.count += 1;
                }
                _ => ranges.push(IdRange {
                    replica: id.replica,
                    start: id.counter,
                    count: 1,
                }),
            }
        }
        ranges
    }
}

/// A run: characters of one device with consecutive counters and consecutive Lamport
/// timestamps, that sit next to each other in the document and are all deleted or all not.
#[derive(Clone, Debug)]
pub struct Run {
    /// The device that typed them (Articulated's "bunch id").
    pub bunch: String,
    /// The counter of the first character; the n-th character has `start + n`.
    pub start: u64,
    /// The Lamport timestamp of the first character; the n-th has `lamport + n`.
    pub lamport: u64,
    /// The characters themselves. A `Vec<char>` rather than a `String`, so that we can
    /// split at any offset (a `String` stores UTF-8 bytes, where one character can take
    /// several bytes).
    pub text: Vec<char>,
    /// Tombstones: the whole run is deleted, or none of it.
    pub deleted: bool,
}

impl Run {
    pub fn len(&self) -> usize {
        self.text.len()
    }

    /// The id of the character at `offset`.
    pub fn id_at(&self, offset: usize) -> ElementId {
        ElementId {
            replica: self.bunch.clone(),
            counter: self.start + offset as u64,
        }
    }

    /// The sort key of the character at `offset`, used by the ordering rule.
    pub(crate) fn key_at(&self, offset: usize) -> (u64, &str) {
        (self.lamport + offset as u64, self.bunch.as_str())
    }

    /// Does `next` simply continue this run, so that the two can become one?
    pub(crate) fn continues_into(&self, next: &Run) -> bool {
        let n = self.len() as u64;
        self.bunch == next.bunch
            && self.start + n == next.start
            && self.lamport + n == next.lamport
            && self.deleted == next.deleted
    }

    /// Cut this run at `offset`: it keeps `[0, offset)` and the rest is returned.
    pub(crate) fn split_off(&mut self, offset: usize) -> Run {
        Run {
            bunch: self.bunch.clone(),
            start: self.start + offset as u64,
            lamport: self.lamport + offset as u64,
            text: self.text.split_off(offset),
            deleted: self.deleted,
        }
    }
}

/// What can go wrong when applying an operation: the id it refers to is not here (yet).
/// The caller (see `replica.rs`) avoids this by waiting until the id has arrived.
#[derive(Debug, PartialEq, Eq)]
pub struct MissingId(pub ElementId);

/// All characters ever inserted, deleted ones included, in document order, as runs kept in
/// a B+ tree (`tree.rs`). This file decides *what* happens (the ordering rule, splitting
/// and joining runs, the cursor); the tree decides *where things are* and answers counting
/// questions in logarithmic time.
#[derive(Default)]
pub struct IdList {
    tree: RunTree,
}

impl IdList {
    /// All runs in document order (the tests look at them).
    #[cfg(test)]
    pub fn runs(&self) -> impl Iterator<Item = &Run> + '_ {
        self.tree.runs()
    }

    /// How many runs, and how many levels the tree has: shown in the header.
    pub fn shape(&self) -> (usize, usize) {
        (self.tree.run_count(), self.tree.depth())
    }

    /// Is the character `id` in the list (deleted or not)?
    pub fn contains(&self, id: &ElementId) -> bool {
        self.tree.locate(id).is_some()
    }

    /// The character right after position `offset` of the run at `at`, as (run, offset).
    fn after(&self, at: RunAt, offset: usize) -> Option<(RunAt, usize)> {
        if offset + 1 < self.tree.run(at).len() {
            Some((at, offset + 1))
        } else {
            self.tree.next_run(at).map(|next| (next, 0))
        }
    }

    /// Insert `text` as one run whose first character gets the id `first` and the Lamport
    /// timestamp `lamport` (the next characters get `first + 1`, `lamport + 1`, ...),
    /// right after the character `after` (`None` = at the very beginning).
    ///
    /// ## The ordering rule (RGA)
    ///
    /// Several devices may insert after the *same* character without knowing about each
    /// other. Every device must still put those insertions in the same order, or the copies
    /// would differ. The rule:
    ///
    /// 1. Start right after `after`.
    /// 2. Skip every character whose `(lamport, device)` is *greater* than ours.
    /// 3. Insert in front of the first character that is smaller (or at the end).
    ///
    /// Why it works, in words: a character with a greater timestamp right after our anchor
    /// is either a concurrent insert at the same spot that wins the tie, or something typed
    /// after such a winner (things typed later always have greater timestamps). Both belong
    /// in front of us. A character with a smaller timestamp was already there when our
    /// author typed, or loses the tie, so we go in front of it.
    ///
    /// Runs make step 2 faster: inside a run the timestamps go up by one per character, so
    /// as soon as one character of a run is greater than ours, the rest of the run is too,
    /// and we can skip the remainder of the run in one go.
    ///
    /// Inserting a whole run at once gives the same result as inserting its characters one
    /// by one, each after the previous: the 2nd character goes right after the 1st, because
    /// whatever follows the 1st has a smaller timestamp than the 2nd. So one run op = one
    /// place to find.
    pub fn insert_run(
        &mut self,
        after: Option<&ElementId>,
        first: ElementId,
        lamport: u64,
        text: &[char],
    ) -> Result<(), MissingId> {
        // Applying the same insert twice must change nothing.
        if text.is_empty() || self.contains(&first) {
            return Ok(());
        }

        // Step 1: the place right after the anchor. `match` must handle every case.
        let mut place = match after {
            None => self.tree.first_run().map(|at| (at, 0)),
            Some(anchor) => match self.tree.locate(anchor) {
                Some((at, offset)) => self.after(at, offset),
                None => return Err(MissingId(anchor.clone())),
            },
        };

        // Step 2: skip what sorts before us. Tuples compare left to right: timestamp first,
        // the device id only breaks a tie. Two devices never share an id, so there is never
        // a full tie. `place` is `None` once we are past the end.
        let ours = (lamport, first.replica.as_str());
        while let Some((at, offset)) = place {
            if self.tree.run(at).key_at(offset) > ours {
                place = self.tree.next_run(at).map(|next| (next, 0));
            } else {
                break;
            }
        }

        // Step 3: insert. In the middle of a run, cut the run first. At the start of a
        // leaf, add to the end of the previous leaf instead: it is the same place in the
        // document, and there the new run can join the run before it.
        let run = Run {
            bunch: first.replica,
            start: first.counter,
            lamport,
            text: text.to_vec(),
            deleted: false,
        };
        let (leaf, index) = match place {
            None => {
                let leaf = self.tree.last_leaf();
                (leaf, self.tree.leaf_len(leaf))
            }
            Some((at, 0)) => match self.tree.prev_run(at) {
                Some((prev_leaf, prev_index)) if prev_leaf != at.0 => (prev_leaf, prev_index + 1),
                _ => at,
            },
            Some((at, offset)) => self.tree.split_run(at, offset),
        };
        let at = self.tree.insert_run(leaf, index, run);
        // While you type, each new character continues your previous run: join them.
        self.tree.merge_in_leaf(at);
        Ok(())
    }

    /// Mark one character as deleted (a tombstone). Deleting twice is harmless.
    ///
    /// The character's run is cut so that the character stands alone, then marked, then
    /// joined with deleted neighbours that continue it (deleting a word letter by letter
    /// ends with one deleted run, not five).
    pub fn delete(&mut self, id: &ElementId) -> Result<(), MissingId> {
        let Some((mut at, offset)) = self.tree.locate(id) else {
            return Err(MissingId(id.clone()));
        };
        if self.tree.run(at).deleted {
            return Ok(());
        }
        // Cut off what comes before the character...
        if offset > 0 {
            at = self.tree.split_run(at, offset);
        }
        // ...and what comes after it. The front (our character) may have moved to another
        // leaf if the leaf was split, so we find it again as "the run before the back".
        if self.tree.run(at).len() > 1 {
            let back = self.tree.split_run(at, 1);
            at = self
                .tree
                .prev_run(back)
                .expect("the back has a run before it");
        }
        self.tree.set_deleted(at);
        self.tree.merge_in_leaf(at);
        Ok(())
    }

    /// Delete every character of a range. All must be here; then the call changes nothing
    /// if it fails.
    pub fn delete_range(&mut self, range: &IdRange) -> Result<(), MissingId> {
        if let Some(missing) = range.ids().find(|id| !self.contains(id)) {
            return Err(MissingId(missing));
        }
        for id in range.ids() {
            self.delete(&id)?;
        }
        Ok(())
    }

    // ---------------------------------------------------------------------------------
    // Reading
    // ---------------------------------------------------------------------------------

    /// The text as a person sees it: all runs that are not deleted.
    pub fn text(&self) -> String {
        self.tree
            .runs()
            .filter(|r| !r.deleted)
            .flat_map(|r| r.text.iter())
            .collect()
    }

    /// The place of `id` counting every character, tombstones included: 0, 1, 2, ...
    /// Locks use it to compare where things are. Logarithmic, thanks to the tree.
    pub fn global_index(&self, id: &ElementId) -> Option<usize> {
        let (at, offset) = self.tree.locate(id)?; // `?` on an Option: return `None` early.
        Some(self.tree.global_index(at, offset))
    }

    /// The number of characters, tombstones included.
    pub fn global_len(&self) -> usize {
        self.tree.len()
    }

    /// How many visible characters have a global index below `global`.
    pub fn visible_below_global(&self, global: usize) -> usize {
        self.tree.visible_below(global)
    }

    /// The visible characters whose global index lies strictly between `lo` and `hi`
    /// (`-1` and the length stand for the start and the end), with their ids.
    pub fn visible_between(&self, lo: i64, hi: i64) -> Vec<(ElementId, char)> {
        let mut out = Vec::new();
        let start = (lo + 1).max(0) as usize;
        let Some((mut at, mut offset)) = self.tree.nth(start) else {
            return out;
        };
        let mut global = start as i64;
        while global < hi {
            let run = self.tree.run(at);
            if !run.deleted {
                out.push((run.id_at(offset), run.text[offset]));
            }
            global += 1;
            match self.after(at, offset) {
                Some(next) => (at, offset) = next,
                None => break,
            }
        }
        out
    }

    /// The id of visible character number `index` (0-based), if there is one.
    pub fn visible_id(&self, index: usize) -> Option<ElementId> {
        let (at, offset) = self.tree.nth_visible(index)?;
        Some(self.tree.run(at).id_at(offset))
    }

    /// The runs around the character `id`, for the inspector: up to `before` runs in front
    /// of its run, its run, and up to `after` runs behind. The `bool` marks `id`'s run.
    pub fn runs_around(
        &self,
        id: Option<&ElementId>,
        before: usize,
        after: usize,
    ) -> Vec<(bool, Run)> {
        let found = id.and_then(|id| self.tree.locate(id)).map(|(at, _)| at);
        let Some(center) = found.or_else(|| self.tree.first_run()) else {
            return Vec::new();
        };
        let mut start = center;
        for _ in 0..before {
            match self.tree.prev_run(start) {
                Some(prev) => start = prev,
                None => break,
            }
        }
        std::iter::successors(Some(start), |at| self.tree.next_run(*at))
            .take_while(|at| *at != center)
            .chain(
                std::iter::successors(Some(center), |at| self.tree.next_run(*at)).take(after + 1),
            )
            .map(|at| (Some(at) == found, self.tree.run(at).clone()))
            .collect()
    }

    // ---------------------------------------------------------------------------------
    // Cursor helpers.
    //
    // The cursor is not stored as an index but as an *anchor*: the id of the character just
    // left of it (`None` = at the very start). When someone else inserts text further up,
    // the anchor stays the same, so the cursor stays next to the same character instead of
    // jumping. This is the same idea as the ids themselves: refer to things, not positions.
    //
    // With the tree, each helper is two logarithmic steps: count the visible characters up
    // to the anchor (walking up), then find the visible character with the number we want
    // (walking down).
    // ---------------------------------------------------------------------------------

    /// How many visible characters are left of the cursor (the anchor itself included).
    pub fn visible_before(&self, anchor: Option<&ElementId>) -> usize {
        match anchor.and_then(|id| self.tree.locate(id)) {
            None => 0,
            Some((at, offset)) => self.tree.visible_through(at, offset),
        }
    }

    /// The last visible character at or before the anchor: what Backspace deletes.
    pub fn visible_at_or_before(&self, anchor: Option<&ElementId>) -> Option<ElementId> {
        let count = self.visible_before(anchor);
        self.visible_id(count.checked_sub(1)?)
    }

    /// The last visible character strictly before `id`: where the cursor goes when it
    /// moves one character to the left of `id`.
    pub fn visible_before_element(&self, id: &ElementId) -> Option<ElementId> {
        let (at, offset) = self.tree.locate(id)?;
        let through = self.tree.visible_through(at, offset);
        let before = if self.tree.run(at).deleted {
            through
        } else {
            through - 1
        };
        self.visible_id(before.checked_sub(1)?)
    }

    /// The first visible character after the anchor: what the Delete key deletes, and
    /// where the cursor goes when moving right.
    pub fn visible_after(&self, anchor: Option<&ElementId>) -> Option<ElementId> {
        self.visible_id(self.visible_before(anchor))
    }

    /// The last visible character of the whole text: where End puts the cursor.
    pub fn last_visible(&self) -> Option<ElementId> {
        self.visible_id(self.tree.visible_len().checked_sub(1)?)
    }

    /// The borders of the text within `radius` visible characters of the cursor: the
    /// visible character just outside on the left (or `None` = start of the text) and just
    /// outside on the right (or `None` = end). Between them lie up to `radius` characters
    /// before the cursor and up to `radius` after it. Locks lock exactly this.
    pub fn around(
        &self,
        anchor: Option<&ElementId>,
        radius: usize,
    ) -> (Option<ElementId>, Option<ElementId>) {
        let cursor = self.visible_before(anchor);
        let left = cursor
            .checked_sub(radius + 1)
            .and_then(|i| self.visible_id(i));
        let right = self.visible_id(cursor + radius);
        (left, right)
    }
}

// Unit tests live next to the code they test. `cargo test` compiles and runs them;
// `#[cfg(test)]` means this module is left out of the normal program.
#[cfg(test)]
mod tests {
    use super::*;

    fn id(replica: &str, counter: u64) -> ElementId {
        ElementId {
            replica: replica.to_string(),
            counter,
        }
    }

    /// Insert one character, as version 1 did.
    fn put(list: &mut IdList, after: Option<ElementId>, at: ElementId, ch: char, lamport: u64) {
        list.insert_run(after.as_ref(), at, lamport, &[ch]).unwrap();
    }

    #[test]
    fn typing_in_order_gives_the_text_in_one_run() {
        let mut list = IdList::default();
        put(&mut list, None, id("a", 1), 'h', 1);
        put(&mut list, Some(id("a", 1)), id("a", 2), 'i', 2);
        assert_eq!(list.text(), "hi");
        assert_eq!(list.runs().count(), 1); // two characters, one run
    }

    #[test]
    fn typing_into_the_middle_splits_the_run_in_three() {
        let mut list = IdList::default();
        list.insert_run(None, id("a", 1), 1, &['h', 'e', 'l', 'l', 'o'])
            .unwrap();
        put(&mut list, Some(id("a", 2)), id("b", 1), 'X', 6);
        assert_eq!(list.text(), "heXllo");
        assert_eq!(list.runs().count(), 3);
    }

    #[test]
    fn deleting_a_word_letter_by_letter_leaves_one_deleted_run() {
        let mut list = IdList::default();
        list.insert_run(None, id("a", 1), 1, &['a', 'b', 'c', 'd', 'e'])
            .unwrap();
        for counter in [2, 4, 3] {
            list.delete(&id("a", counter)).unwrap();
        }
        assert_eq!(list.text(), "ae");
        // [a:1 "a"] [a:2-4 deleted] [a:5 "e"]
        assert_eq!(list.runs().count(), 3);
        assert!(list.runs().nth(1).unwrap().deleted);
    }

    #[test]
    fn a_deleted_character_still_anchors_inserts() {
        let mut list = IdList::default();
        put(&mut list, None, id("a", 1), 'x', 1);
        list.delete(&id("a", 1)).unwrap();
        // Someone who had not seen the delete types after "x": it still has a place.
        put(&mut list, Some(id("a", 1)), id("b", 1), 'y', 2);
        assert_eq!(list.text(), "y");
    }

    #[test]
    fn concurrent_inserts_at_one_spot_are_ordered_the_same_everywhere() {
        let mut one = IdList::default();
        let mut two = IdList::default();
        put(&mut one, None, id("a", 1), 'A', 1);
        put(&mut one, None, id("b", 1), 'B', 1);
        put(&mut two, None, id("b", 1), 'B', 1);
        put(&mut two, None, id("a", 1), 'A', 1);
        assert_eq!(one.text(), two.text());
    }

    /// The worked example from the walkthrough: Ana types X after "a" while Ben types Y and
    /// then Z after "a". Both copies must end with "aYZXb".
    #[test]
    fn worked_example_from_the_walkthrough() {
        let base = |list: &mut IdList| {
            put(list, None, id("A", 1), 'a', 1);
            put(list, Some(id("A", 1)), id("A", 2), 'b', 2);
        };
        let x = |list: &mut IdList| put(list, Some(id("A", 1)), id("A", 3), 'X', 3);
        let y = |list: &mut IdList| put(list, Some(id("A", 1)), id("B", 1), 'Y', 3);
        let z = |list: &mut IdList| put(list, Some(id("B", 1)), id("B", 2), 'Z', 4);

        let mut ana = IdList::default();
        base(&mut ana);
        x(&mut ana);
        assert_eq!(ana.text(), "aXb");
        y(&mut ana);
        assert_eq!(ana.text(), "aYXb");
        z(&mut ana);

        let mut ben = IdList::default();
        base(&mut ben);
        y(&mut ben);
        z(&mut ben);
        assert_eq!(ben.text(), "aYZb");
        x(&mut ben);

        assert_eq!(ana.text(), "aYZXb");
        assert_eq!(ben.text(), "aYZXb");
    }

    #[test]
    fn a_run_lands_where_its_characters_one_by_one_would() {
        // Ben's "YZ" as one run, against the same two characters inserted one by one.
        let setup = |list: &mut IdList| {
            put(list, None, id("A", 1), 'a', 1);
            put(list, Some(id("A", 1)), id("A", 2), 'b', 2);
            put(list, Some(id("A", 1)), id("A", 3), 'X', 3);
        };
        let mut as_run = IdList::default();
        setup(&mut as_run);
        as_run
            .insert_run(Some(&id("A", 1)), id("B", 1), 3, &['Y', 'Z'])
            .unwrap();
        let mut one_by_one = IdList::default();
        setup(&mut one_by_one);
        put(&mut one_by_one, Some(id("A", 1)), id("B", 1), 'Y', 3);
        put(&mut one_by_one, Some(id("B", 1)), id("B", 2), 'Z', 4);
        assert_eq!(as_run.text(), one_by_one.text());
    }

    #[test]
    fn an_unknown_anchor_is_reported_not_guessed() {
        let mut list = IdList::default();
        let result = list.insert_run(Some(&id("z", 9)), id("a", 1), 1, &['x']);
        assert_eq!(result, Err(MissingId(id("z", 9))));
        assert_eq!(list.text(), "");
    }

    #[test]
    fn ids_pack_into_ranges() {
        let ranges = IdRange::pack(vec![id("a", 3), id("b", 1), id("a", 1), id("a", 2)]);
        assert_eq!(
            ranges,
            vec![
                IdRange {
                    replica: "a".into(),
                    start: 1,
                    count: 3
                },
                IdRange {
                    replica: "b".into(),
                    start: 1,
                    count: 1
                },
            ]
        );
    }

    #[test]
    fn around_the_cursor_reaches_radius_characters_each_way() {
        let mut list = IdList::default();
        list.insert_run(None, id("a", 1), 1, &['a', 'b', 'c', 'd', 'e', 'f'])
            .unwrap();
        // Cursor after "c", radius 2: "bc" and "de" are inside; "a" and "f" are the borders.
        assert_eq!(
            list.around(Some(&id("a", 3)), 2),
            (Some(id("a", 1)), Some(id("a", 6)))
        );
        // Deleted characters do not count: delete "b", and the left border moves to before "a".
        list.delete(&id("a", 2)).unwrap();
        assert_eq!(list.around(Some(&id("a", 3)), 2), (None, Some(id("a", 6))));
    }

    // -----------------------------------------------------------------------------------
    // The tree against a reference.
    //
    // `Reference` is version 1's list: one element per character in a plain `Vec`, the
    // ordering rule written out directly. It is slow but obviously right. The test makes
    // thousands of random edits to both and checks after every one that they agree, and
    // that the tree keeps all its own rules (`RunTree::check`).
    // -----------------------------------------------------------------------------------

    #[derive(Default)]
    struct Reference {
        items: Vec<(ElementId, char, u64, bool)>,
    }

    impl Reference {
        fn index(&self, id: &ElementId) -> usize {
            self.items.iter().position(|item| &item.0 == id).unwrap()
        }

        fn insert(&mut self, after: Option<&ElementId>, id: ElementId, ch: char, lamport: u64) {
            let mut i = after.map_or(0, |a| self.index(a) + 1);
            while i < self.items.len()
                && (self.items[i].2, &self.items[i].0.replica) > (lamport, &id.replica)
            {
                i += 1;
            }
            self.items.insert(i, (id, ch, lamport, false));
        }

        fn delete(&mut self, id: &ElementId) {
            let i = self.index(id);
            self.items[i].3 = true;
        }

        fn visible(&self) -> Vec<ElementId> {
            self.items
                .iter()
                .filter(|i| !i.3)
                .map(|i| i.0.clone())
                .collect()
        }

        fn text(&self) -> String {
            self.items.iter().filter(|i| !i.3).map(|i| i.1).collect()
        }
    }

    #[test]
    fn the_tree_agrees_with_a_simple_list_through_random_edits() {
        let mut seed: u64 = 12345;
        let mut random = move |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        let mut list = IdList::default();
        let mut reference = Reference::default();
        let devices = ["aa", "bb", "cc"];
        let mut counters = [0u64; 3];
        let mut lamport = 0;
        for step in 0..3000 {
            let visible = reference.visible();
            if !visible.is_empty() && random(3) == 0 {
                let target = &visible[random(visible.len() as u64) as usize];
                list.delete(target).unwrap();
                reference.delete(target);
            } else {
                let device = random(3) as usize;
                let all: Vec<ElementId> = reference.items.iter().map(|i| i.0.clone()).collect();
                let after = if all.is_empty() || random(10) == 0 {
                    None
                } else {
                    Some(all[random(all.len() as u64) as usize].clone())
                };
                let len = 1 + random(4);
                let text: Vec<char> = (0..len)
                    .map(|_| (b'a' + random(26) as u8) as char)
                    .collect();
                let first = ElementId {
                    replica: devices[device].to_string(),
                    counter: counters[device] + 1,
                };
                list.insert_run(after.as_ref(), first.clone(), lamport + 1, &text)
                    .unwrap();
                // The reference gets the same run as single characters, each after the last.
                let mut previous = after;
                for (i, ch) in text.iter().enumerate() {
                    let id = ElementId {
                        replica: first.replica.clone(),
                        counter: first.counter + i as u64,
                    };
                    reference.insert(previous.as_ref(), id.clone(), *ch, lamport + 1 + i as u64);
                    previous = Some(id);
                }
                counters[device] += len;
                lamport += len;
            }
            list.tree.check();
            assert_eq!(list.text(), reference.text(), "step {step}");
            // Spot-check the counting answers against the reference.
            let visible = reference.visible();
            if !visible.is_empty() {
                let k = random(visible.len() as u64) as usize;
                assert_eq!(
                    list.visible_id(k).as_ref(),
                    Some(&visible[k]),
                    "step {step}"
                );
                assert_eq!(list.visible_before(Some(&visible[k])), k + 1, "step {step}");
                let g = reference.index(&visible[k]);
                assert_eq!(list.global_index(&visible[k]), Some(g), "step {step}");
            }
        }
        // By now the tree has many levels.
        assert!(list.tree.depth() >= 3, "depth {}", list.tree.depth());
    }

    /// Not a correctness test: a timing. Run it with
    /// `cargo test --release -- --ignored --nocapture timing`.
    /// Every step inserts one character after a random earlier one (so almost every
    /// character becomes its own run, the worst case for runs) and asks where the cursor
    /// would be (`visible_before`), as the editor does on every redraw.
    #[test]
    #[ignore]
    fn timing_random_inserts() {
        let mut seed: u64 = 777;
        let mut random = move |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        for n in [5_000u64, 20_000, 50_000] {
            let mut list = IdList::default();
            let mut ids: Vec<ElementId> = Vec::new();
            let started = std::time::Instant::now();
            for k in 1..=n {
                let after = if ids.is_empty() {
                    None
                } else {
                    Some(ids[random(ids.len() as u64) as usize].clone())
                };
                let new_id = id("a", k);
                list.insert_run(after.as_ref(), new_id.clone(), k, &['x'])
                    .unwrap();
                std::hint::black_box(list.visible_before(Some(&new_id)));
                ids.push(new_id);
            }
            let took = started.elapsed();
            println!(
                "{n:>6} random inserts: {:>8.1} ms ({:.2} µs each)",
                took.as_secs_f64() * 1000.0,
                took.as_secs_f64() * 1e6 / n as f64
            );
        }
    }
}

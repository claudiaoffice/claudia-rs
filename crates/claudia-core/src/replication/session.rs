//! Lock sessions (D3028; P2P design, decision 26): typing into the locked text, kept privately on the device.

use serde::{Deserialize, Serialize};

mod changes;
#[cfg(test)]
mod model_tests;
mod result;
mod slot;
#[cfg(test)]
mod tests;

use changes::{Change, Unit};
pub use slot::SessionChar;
use slot::Slot;

use super::{AuthorId, Branch, Dot, DotRange, Key, Sequence};

/// Counts a slot a lookup visits: the cost guard of Taiga #1140 counts them, and only it.
#[cfg(test)]
fn visited() {
    tests::VISITED.with(|visited| visited.set(visited.get() + 1));
}

#[cfg(not(test))]
fn visited() {}

/// The locked text and cursor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct LockedText {
    slots: Vec<Slot>,
    cursor: usize,
}

impl LockedText {
    /// Leaves out the kept characters `here` refuses, the cursor staying between the same characters.
    fn keep_only(&mut self, here: &impl Fn(Dot) -> bool) {
        let stays = |slot: &Slot| slot.kept_by(here);
        let at = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.is_visible())
            .nth(self.cursor)
            .map_or(self.slots.len(), |(index, _)| index);
        self.cursor = self.slots[..at]
            .iter()
            .filter(|slot| slot.is_visible() && stays(slot))
            .count();
        self.slots.retain(stays);
    }
}

/// What the last keystroke did, so that an undo unit is a word or what was typed before a pause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Keystroke {
    Typing,
    Deleting,
}

/// A lock session (D3028): the locked text, the stretch of one text a lock holds, kept privately on the device while
/// the claimant types. Others see its [`Session::preview`]; characters typed and deleted again never get ids; at the
/// end its [`Session::result`] is a few inserts and at most one delete, one step and one undo unit. While it is
/// live, undo works on the locked text, a word or what was typed before a pause at a time; a keystroke clears what
/// there is to redo. Each undo and redo unit is kept as the changes that take the locked text back (D3079). It is saved on the device as it goes, so that a crash loses nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    author: AuthorId,
    /// Its claim; none on a branch not started yet, where nobody else can be (agreed on Taiga #1014).
    claim: Option<Dot>,
    /// Its branch: a session recovered after a crash goes back onto it.
    branch: Branch,
    /// The id its result takes, once it is being made: a session recovered after a crash in between is not made twice.
    result: Option<Dot>,
    text: Key,
    /// The character before the stretch, which the first new characters go after; `None` at the start of the text.
    left: Option<Dot>,
    locked_text: LockedText,
    undo: Vec<Unit>,
    redo: Vec<Unit>,
    /// The local number the next character typed takes: never one given before in the session, so that a number
    /// undone and still held by the window names no other character (D3120).
    next_local: u64,
    last: Option<(Keystroke, u64)>,
    began: u64,
    /// After how long without a keystroke an undo unit ends.
    pause: u64,
}

/// Where a session begins: the claim, if any, the branch's heads, the text and the visible stretch of it held.
#[derive(Debug, Clone)]
pub(crate) struct Start<'a> {
    pub(crate) author: AuthorId,
    pub(crate) time: u64,
    pub(crate) claim: Option<Dot>,
    pub(crate) branch: Branch,
    pub(crate) key: Key,
    pub(crate) text: &'a Sequence<char>,
    pub(crate) stretch: std::ops::Range<usize>,
    pub(crate) cursor: usize,
    pub(crate) pause: u64,
}

impl Session {
    /// A session on the visible characters of `start.stretch`, its cursor `start.cursor` characters into it.
    pub(crate) fn begin(start: &Start<'_>) -> Self {
        let left = start
            .stretch
            .start
            .checked_sub(1)
            .and_then(|before| start.text.id_at(before));
        let text: Vec<char> = start.text.text().chars().collect();
        let slots: Vec<Slot> = start
            .stretch
            .clone()
            .filter_map(|position| {
                Some(Slot::Kept {
                    id: start.text.id_at(position)?,
                    character: *text.get(position)?,
                    removed: false,
                })
            })
            .collect();
        let cursor = start.cursor.min(slots.len());
        Self {
            author: start.author,
            claim: start.claim,
            branch: start.branch.clone(),
            result: None,
            text: start.key.clone(),
            left,
            locked_text: LockedText { slots, cursor },
            undo: Vec::new(),
            redo: Vec::new(),
            next_local: 1,
            last: None,
            began: start.time,
            pause: start.pause,
        }
    }

    /// The ids a session on the visible characters `stretch` of `text` holds: the character before them, which typing
    /// at the start of the stretch goes after, and every character from there to the last of them, deleted ones
    /// included, which a colleague who had not seen the delete may still type after.
    pub(crate) fn holds(text: &Sequence<char>, stretch: std::ops::Range<usize>) -> Vec<DotRange> {
        let first = stretch.start.checked_sub(1).unwrap_or(stretch.start);
        let last = stretch.end.checked_sub(1).filter(|&last| last >= first);
        let (Some(first), Some(last)) = (text.id_at(first), last.and_then(|last| text.id_at(last))) else {
            return Vec::new();
        };
        let mut ranges = Vec::new();
        for dot in text.dots_between(first, last) {
            extend(&mut ranges, dot);
        }
        ranges
    }

    /// Who types in it.
    #[must_use]
    pub fn author(&self) -> AuthorId {
        self.author
    }

    /// Its claim, if it has one.
    #[must_use]
    pub fn claim(&self) -> Option<Dot> {
        self.claim
    }

    /// The branch it is on.
    #[must_use]
    pub fn branch(&self) -> &Branch {
        &self.branch
    }

    /// Puts the session on `branch`, its claim kept (D3120: a device that goes apart ends it there).
    pub(crate) fn set_branch(&mut self, branch: Branch) {
        self.branch = branch;
    }

    /// The id its result takes, once it is being made.
    pub(crate) fn result_id(&self) -> Option<Dot> {
        self.result
    }

    /// Records that its result takes the id `id`, or that it is not being made after all.
    pub(crate) fn making(&mut self, id: Option<Dot>) {
        self.result = id;
    }

    /// The text it holds a stretch of.
    #[must_use]
    pub fn text(&self) -> &Key {
        &self.text
    }

    /// The held stretch as the claimant sees it now: what the others see as a preview (P2P design, decision 26).
    #[must_use]
    pub fn preview(&self) -> String {
        self.locked_text().map(|(_, character)| character).collect()
    }

    /// The locked text as the claimant sees it now, in order (Taiga #1117): each visible character with its name, a
    /// kept one by its dot and a new one by its local number (D3120). Kept characters the session removed are left
    /// out. What the typing window shows of the stretch, for the document host to compare with what it holds: in the
    /// branch's text it stands in place of [`Session::stretch_ids`], right after [`Session::before_stretch`], which
    /// bound the stretch also when every kept character is removed.
    pub fn locked_text(&self) -> impl Iterator<Item = (SessionChar, char)> + '_ {
        self.locked_text
            .slots
            .iter()
            .filter(|slot| slot.is_visible())
            .map(|slot| (slot.name(), slot.character()))
    }

    /// The cursor: how many visible characters of the stretch are before it.
    #[must_use]
    pub fn cursor(&self) -> usize {
        self.locked_text.cursor
    }

    /// Puts the cursor `cursor` characters into the stretch, at most at its end.
    pub fn move_to(&mut self, cursor: usize) {
        self.locked_text.cursor = cursor.min(self.visible());
    }

    /// Puts the cursor right after the character `after`, or at the head of the text for `None`: after a character
    /// of the locked text, where it stands, or where its tombstone stands if the session deleted it; after the
    /// character before the stretch at its start. Returns false, leaving the cursor where it is, for any other
    /// character, which the session does not hold: then the host ends it and claims anew (D3120).
    pub fn move_after(&mut self, after: Option<SessionChar>) -> bool {
        let Some(cursor) = self.cursor_after(after) else {
            return false;
        };
        self.locked_text.cursor = cursor;
        true
    }

    /// The character the cursor is right after: one of the locked text, the character before the stretch at its
    /// start, or `None` at the head of the text.
    #[must_use]
    pub fn caret(&self) -> Option<SessionChar> {
        match self.locked_text.cursor.checked_sub(1) {
            None => self.left.map(SessionChar::Dot),
            Some(before) => self
                .locked_text
                .slots
                .iter()
                .filter(|slot| slot.is_visible())
                .nth(before)
                .map(Slot::name),
        }
    }

    /// Whether `character` is one of the locked text, a kept one the session deleted included: one it may delete.
    /// The character before the stretch is not, and neither is one typed and deleted again.
    #[must_use]
    pub fn contains(&self, character: SessionChar) -> bool {
        self.index_of(character).is_some()
    }

    /// The character before the stretch, which typing at its start goes after; `None` when it starts at the head.
    #[must_use]
    pub fn before_stretch(&self) -> Option<Dot> {
        self.left
    }

    /// Takes in that the branch no longer holds some of the characters the session held (Taiga #1115): the kept ones
    /// `here` refuses leave the locked text, as in every undo and redo, so that the result neither goes after them nor
    /// deletes them, and `left` becomes the character before the stretch. Typing after a character left out then goes
    /// after the kept one before it; a delete of one is lost, and the character shows again at its release.
    pub(crate) fn keep_only(&mut self, here: impl Fn(Dot) -> bool, left: Option<Dot>) {
        self.left = left;
        // Every state an undo or redo brings back holds the same kept characters, removed or not: a keystroke never
        // adds or takes away one. So when `here` refuses none of them, nothing changes.
        if self.locked_text.slots.iter().all(|slot| slot.kept_by(&here)) {
            return;
        }
        self.undo = changes::kept_only(&self.locked_text, std::mem::take(&mut self.undo), &here);
        self.redo = changes::kept_only(&self.locked_text, std::mem::take(&mut self.redo), &here);
        self.locked_text.keep_only(&here);
    }

    /// The ids of the stretch's kept characters, in order, those the session deleted included: what the preview spans.
    #[must_use]
    pub fn stretch_ids(&self) -> Vec<Dot> {
        self.locked_text
            .slots
            .iter()
            .filter_map(|slot| match *slot {
                Slot::Kept { id, .. } => Some(id),
                Slot::New { .. } => None,
            })
            .collect()
    }

    /// Deletes the characters of the locked text from `first` to `last`, both included, whichever stands first, at
    /// `time`: one keystroke, so one undo unit or part of a series of deletes. The cursor goes to where the range
    /// was. Returns false, deleting nothing, when an end is not one of the locked text ([`Session::contains`]).
    pub fn delete_range(&mut self, first: SessionChar, last: SessionChar, time: u64) -> bool {
        let (Some(one), Some(other)) = (self.index_of(first), self.index_of(last)) else {
            return false;
        };
        let (start, end) = (one.min(other), one.max(other));
        // D3126: one keystroke, so that Backspaces sent one by one still undo as one series.
        self.keystroke(Keystroke::Deleting, false, time);
        // Taiga #1140: in one change, so that deleting a long paste costs work in proportion to its length.
        let slots = self.locked_text.slots[start..=end]
            .iter()
            .cloned()
            .filter_map(Slot::deleted)
            .collect();
        let cursor = self.visible_before(start);
        self.change(Change {
            at: start,
            len: end + 1 - start,
            slots,
            cursor,
        });
        true
    }

    /// Types `typed` at the cursor at `time`. Returns the local number of its first character, the others taking
    /// the numbers after it; `None` when nothing was typed.
    pub fn type_text(&mut self, typed: &str, time: u64) -> Option<u64> {
        if typed.is_empty() {
            return None;
        }
        let first = self.next_local;
        // Taiga #1140: the cursor's slot is looked up once, and the characters of each undo unit go in at once, so a
        // paste costs work in proportion to its length. Each new character stands right before the slot found.
        let mut index = self.slot_index(self.locked_text.cursor);
        let mut typing = Vec::new();
        for character in typed.chars() {
            if self.begins_unit(Keystroke::Typing, character.is_whitespace(), time) {
                index = self.put(index, &mut typing);
                self.undo.push(Unit::new());
            }
            self.took(Keystroke::Typing, time);
            typing.push(Slot::New {
                local: self.next_local,
                character,
            });
            self.next_local += 1;
        }
        self.put(index, &mut typing);
        Some(first)
    }

    /// Puts the new characters `typing` in at `index`, the cursor after them. Returns the index after them.
    fn put(&mut self, index: usize, typing: &mut Vec<Slot>) -> usize {
        let count = typing.len();
        if count > 0 {
            self.change(Change {
                at: index,
                len: 0,
                slots: std::mem::take(typing),
                cursor: self.locked_text.cursor + count,
            });
        }
        index + count
    }

    /// Deletes the character before the cursor at `time`. Returns false at the start of the stretch, whose edge is
    /// not held.
    pub fn backspace(&mut self, time: u64) -> bool {
        if self.locked_text.cursor == 0 {
            return false;
        }
        self.keystroke(Keystroke::Deleting, false, time);
        let cursor = self.locked_text.cursor - 1;
        self.delete_slot(self.slot_index(cursor), cursor);
        true
    }

    /// Deletes the character after the cursor at `time`. Returns false at the end of the stretch.
    pub fn delete_forward(&mut self, time: u64) -> bool {
        if self.locked_text.cursor >= self.visible() {
            return false;
        }
        self.keystroke(Keystroke::Deleting, false, time);
        self.delete_slot(self.slot_index(self.locked_text.cursor), self.locked_text.cursor);
        true
    }

    /// Undoes the last unit of the session: a word, a series of deletes, or what was typed before a pause. Returns
    /// false when there is none: then Ctrl-Z ends the session, and the next one undoes steps of the history (agreed on
    /// Taiga #1012).
    pub fn undo(&mut self) -> bool {
        let Some(unit) = self.undo.pop() else {
            return false;
        };
        self.redo.push(self.locked_text.take_back(unit));
        self.last = None;
        true
    }

    /// Redoes the last unit undone. Returns false when there is none.
    pub fn redo(&mut self) -> bool {
        let Some(unit) = self.redo.pop() else {
            return false;
        };
        self.undo.push(self.locked_text.take_back(unit));
        self.last = None;
        true
    }

    /// Whether the session is to end at `now` (D3028): nothing typed for `idle` seconds, or `longest` seconds since it
    /// began.
    #[must_use]
    pub fn is_over(&self, now: u64, idle: u64, longest: u64) -> bool {
        now >= self.deadline(idle, longest)
    }

    /// The first second at which the session is to end ([`Session::is_over`]): `idle` seconds after its last keystroke,
    /// or after it began if none, and at the latest `longest` seconds after it began. The document host wakes then.
    #[must_use]
    pub fn deadline(&self, idle: u64, longest: u64) -> u64 {
        let quiet_since = self.last.map_or(self.began, |(_, time)| time);
        quiet_since.saturating_add(idle).min(self.began.saturating_add(longest))
    }

    /// Takes in a keystroke of `kind` at `time`: it starts a new undo unit after a word, a change of kind or a pause,
    /// and clears what there is to redo.
    fn keystroke(&mut self, kind: Keystroke, ends_word: bool, time: u64) {
        if self.begins_unit(kind, ends_word, time) {
            self.undo.push(Unit::new());
        }
        self.took(kind, time);
    }

    /// Whether a keystroke of `kind` at `time` begins a new undo unit: after a word, a change of kind or a pause.
    fn begins_unit(&self, kind: Keystroke, ends_word: bool, time: u64) -> bool {
        !self
            .last
            .is_some_and(|(last, at)| last == kind && time.saturating_sub(at) < self.pause && !ends_word)
    }

    /// Records a keystroke of `kind` at `time`, which clears what there is to redo.
    fn took(&mut self, kind: Keystroke, time: u64) {
        self.redo.clear();
        self.last = Some((kind, time));
    }

    /// Deletes the slot at `index`, the cursor going to `cursor`: a new character goes, a kept one is marked removed.
    fn delete_slot(&mut self, index: usize, cursor: usize) {
        let slots = self.locked_text.slots[index].clone().deleted().into_iter().collect();
        self.change(Change {
            at: index,
            len: 1,
            slots,
            cursor,
        });
    }

    /// Makes `change` to the locked text, as part of the undo unit of the keystroke that made it (Taiga #1140).
    fn change(&mut self, change: Change) {
        let back = self.locked_text.apply(change);
        if let Some(unit) = self.undo.last_mut() {
            unit.push(back);
        }
    }

    /// The cursor right after `after`, as [`Session::move_after`] puts it, if the session holds that character.
    fn cursor_after(&self, after: Option<SessionChar>) -> Option<usize> {
        if after == self.left.map(SessionChar::Dot) {
            return Some(0);
        }
        let index = self.index_of(after?)?;
        Some(self.visible_before(index + 1))
    }

    /// The slots in order, each counted as visited.
    fn slots(&self) -> impl Iterator<Item = &Slot> + '_ {
        self.locked_text.slots.iter().inspect(|_| visited())
    }

    /// The index of the slot `character` names.
    fn index_of(&self, character: SessionChar) -> Option<usize> {
        self.slots().position(|slot| slot.is(character))
    }

    /// How many of the first `count` slots are visible.
    fn visible_before(&self, count: usize) -> usize {
        self.slots().take(count).filter(|slot| slot.is_visible()).count()
    }

    /// How many characters are visible.
    fn visible(&self) -> usize {
        self.slots().filter(|slot| slot.is_visible()).count()
    }

    /// The index of the visible slot number `visible`, or the end.
    fn slot_index(&self, visible: usize) -> usize {
        self.slots()
            .enumerate()
            .filter(|(_, slot)| slot.is_visible())
            .nth(visible)
            .map_or(self.locked_text.slots.len(), |(index, _)| index)
    }
}

/// Adds `dot` to `ranges`, joining it to the last range when it follows it.
fn extend(ranges: &mut Vec<DotRange>, dot: Dot) {
    match ranges.last_mut() {
        Some(range) if range.opening == dot.opening && range.last.checked_add(1) == Some(dot.counter) => {
            range.last = dot.counter;
        }
        _ => ranges.push(DotRange::of(dot)),
    }
}

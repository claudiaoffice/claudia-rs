//! Lock sessions (D3028; P2P design, decision 26): typing into a private working copy of the text a lock holds.

use serde::{Deserialize, Serialize};

use super::{AuthorId, Branch, Dot, DotRange, Key, Primitive, Primitives, Sequence};

/// One place in a session's working copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum Slot {
    /// A character that was there when the session began: the others know its id, so it can only be marked removed.
    Kept { id: Dot, character: char, removed: bool },
    /// A character typed in the session: nobody else knows it, so it has no id until the release.
    New(char),
}

impl Slot {
    fn is_visible(&self) -> bool {
        !matches!(self, Self::Kept { removed: true, .. })
    }

    fn character(&self) -> char {
        match *self {
            Self::Kept { character, .. } | Self::New(character) => character,
        }
    }
}

/// The working copy and cursor, as an undo in the session brings them back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Copy {
    slots: Vec<Slot>,
    cursor: usize,
}

/// What the last keystroke did, so that an undo unit is a word or what was typed before a pause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Keystroke {
    Typing,
    Deleting,
}

/// A lock session (D3028): the holder's private working copy of the text a lock holds, a stretch of one text. Others
/// see its [`Session::preview`]; characters typed and deleted again never get ids; at the end its
/// [`Session::result`] is a few run inserts and at most one delete, one step and one undo unit. While it is live, undo
/// works on the working copy, a word or what was typed before a pause at a time; a keystroke clears what there is to
/// redo. It is saved as the device's draft as it goes, so that a crash loses nothing.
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
    copy: Copy,
    undo: Vec<Copy>,
    redo: Vec<Copy>,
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
            copy: Copy { slots, cursor },
            undo: Vec::new(),
            redo: Vec::new(),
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

    /// The held stretch as the holder sees it now: what the others see as a preview (P2P design, decision 26).
    #[must_use]
    pub fn preview(&self) -> String {
        self.copy
            .slots
            .iter()
            .filter(|slot| slot.is_visible())
            .map(Slot::character)
            .collect()
    }

    /// The cursor: how many visible characters of the stretch are before it.
    #[must_use]
    pub fn cursor(&self) -> usize {
        self.copy.cursor
    }

    /// Puts the cursor `cursor` characters into the stretch, at most at its end.
    pub fn move_to(&mut self, cursor: usize) {
        self.copy.cursor = cursor.min(self.visible());
    }

    /// Types `typed` at the cursor at `time`.
    pub fn type_text(&mut self, typed: &str, time: u64) {
        for character in typed.chars() {
            self.keystroke(Keystroke::Typing, character.is_whitespace(), time);
            let index = self.slot_index(self.copy.cursor);
            self.copy.slots.insert(index, Slot::New(character));
            self.copy.cursor += 1;
        }
    }

    /// Deletes the character before the cursor at `time`. Returns false at the start of the stretch, whose edge is
    /// not held.
    pub fn backspace(&mut self, time: u64) -> bool {
        if self.copy.cursor == 0 {
            return false;
        }
        self.keystroke(Keystroke::Deleting, false, time);
        self.copy.cursor -= 1;
        self.remove(self.slot_index(self.copy.cursor));
        true
    }

    /// Deletes the character after the cursor at `time`. Returns false at the end of the stretch.
    pub fn delete_forward(&mut self, time: u64) -> bool {
        if self.copy.cursor >= self.visible() {
            return false;
        }
        self.keystroke(Keystroke::Deleting, false, time);
        self.remove(self.slot_index(self.copy.cursor));
        true
    }

    /// Undoes the last unit of the session: a word, a run of deletes, or what was typed before a pause. Returns false
    /// when there is none: then Ctrl-Z ends the session, and the next one undoes steps of the history (agreed on
    /// Taiga #1012).
    pub fn undo(&mut self) -> bool {
        let Some(before) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(&mut self.copy, before));
        self.last = None;
        true
    }

    /// Redoes the last unit undone. Returns false when there is none.
    pub fn redo(&mut self) -> bool {
        let Some(after) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(&mut self.copy, after));
        self.last = None;
        true
    }

    /// Whether the session is to end at `now` (D3028): nothing typed for `idle` seconds, or `longest` seconds since it
    /// began.
    #[must_use]
    pub fn is_over(&self, now: u64, idle: u64, longest: u64) -> bool {
        let quiet_since = self.last.map_or(self.began, |(_, time)| time);
        now.saturating_sub(quiet_since) >= idle || now.saturating_sub(self.began) >= longest
    }

    /// What the session leaves (P2P design, decision 26): one insert for each run of new characters, after the kept
    /// character before it (removed or not) or the character before the stretch, and at most one delete, of the kept
    /// characters removed. Characters typed and deleted again leave nothing.
    #[must_use]
    pub fn result(&self) -> Primitives {
        let mut primitives = Vec::new();
        let mut removed: Vec<DotRange> = Vec::new();
        let mut after = self.left;
        let mut run = String::new();
        for slot in &self.copy.slots {
            match *slot {
                Slot::New(character) => run.push(character),
                Slot::Kept { id, removed: gone, .. } => {
                    self.flush(&mut primitives, after, &mut run);
                    if gone {
                        extend(&mut removed, id);
                    }
                    after = Some(id);
                }
            }
        }
        self.flush(&mut primitives, after, &mut run);
        if !removed.is_empty() {
            primitives.push(Primitive::Delete {
                sequence: self.text.clone(),
                ranges: removed,
            });
        }
        Primitives(primitives)
    }

    /// Ends the run of new characters `run`, if any, as an insert after `after`.
    fn flush(&self, primitives: &mut Vec<Primitive>, after: Option<Dot>, run: &mut String) {
        if !run.is_empty() {
            primitives.push(Primitive::Insert {
                sequence: self.text.clone(),
                after,
                text: std::mem::take(run),
            });
        }
    }

    /// Takes in a keystroke of `kind` at `time`: it starts a new undo unit after a word, a change of kind or a pause,
    /// and clears what there is to redo.
    fn keystroke(&mut self, kind: Keystroke, ends_word: bool, time: u64) {
        let continues = self
            .last
            .is_some_and(|(last, at)| last == kind && time.saturating_sub(at) < self.pause && !ends_word);
        if !continues {
            self.undo.push(self.copy.clone());
        }
        self.redo.clear();
        self.last = Some((kind, time));
    }

    /// Removes the slot at `index`: a new character goes, a kept one is marked removed.
    fn remove(&mut self, index: usize) {
        match &mut self.copy.slots[index] {
            Slot::New(_) => {
                self.copy.slots.remove(index);
            }
            Slot::Kept { removed, .. } => *removed = true,
        }
    }

    /// How many characters are visible.
    fn visible(&self) -> usize {
        self.copy.slots.iter().filter(|slot| slot.is_visible()).count()
    }

    /// The index of the visible slot number `visible`, or the end.
    fn slot_index(&self, visible: usize) -> usize {
        self.copy
            .slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.is_visible())
            .nth(visible)
            .map_or(self.copy.slots.len(), |(index, _)| index)
    }
}

/// Adds `dot` to `ranges`, joining it to the last range when it follows it.
fn extend(ranges: &mut Vec<DotRange>, dot: Dot) {
    match ranges.last_mut() {
        Some(range) if range.device == dot.device && range.last.checked_add(1) == Some(dot.counter) => {
            range.last = dot.counter;
        }
        _ => ranges.push(DotRange::of(dot)),
    }
}

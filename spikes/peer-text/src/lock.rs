//! # Locks and lock sessions (new in version 2)
//!
//! A **lock** says "this stretch of text is mine for now". Every peer learns about it (locks
//! travel like ops, but are not part of the history) and refuses to let its own person edit
//! there.
//!
//! What gets locked is `LOCK_RADIUS` visible characters on each side of the cursor (version
//! 2 locked the whole line). The two characters just outside that stretch are the lock's
//! **borders**; while the holder types, the locked text grows between them.
//! Following our discussion, a lock is checked only by the program that would make an edit,
//! never by a peer receiving one: otherwise two copies could disagree, depending on whether
//! the lock or the edit reached them first.
//!
//! A **lock session** is what the lock holder gets in return. While the lock lasts, nobody
//! else can see the characters the holder types, or refer to them. So there is no need to
//! give them ids yet. The holder edits a private working copy of the locked text; others
//! only see a preview of it. At release, the session becomes ordinary ops:
//!
//! * one insert op per stretch of new text (a run), anchored on a character that existed
//!   before the lock (or on the left border);
//! * at most one delete op, for the old characters the holder removed.
//!
//! Characters typed and deleted again during the session never leave the machine: no id,
//! no op, no tombstone anywhere. That is the saving.
//!
//! The four conditions we agreed on, and where they show up in the code:
//!
//! 1. only characters created during the session can vanish: old characters are `Kept`
//!    slots, which can only be marked `removed`, so they still get a delete op (`finish`);
//! 2. others see a preview, not history: `Session::text` is sent as a `Preview` message;
//! 3. the release is ordinary id ops: `finish` anchors every run on an existing id;
//! 4. history is coarser: the history gets the result of the session, not each keystroke.

use serde::{Deserialize, Serialize};

use crate::id_list::{ElementId, IdList};

/// How many visible characters on each side of the cursor a lock covers. Change it and
/// rebuild: 5 means up to 5 characters before the cursor and up to 5 after it.
pub const LOCK_RADIUS: usize = 5;

/// A lock on the text between two borders: the visible character just before the locked
/// stretch and the one just after it. `None` as a border means the start or end of the
/// text. Borders are ids, so the locked stretch stays the same text when others edit
/// elsewhere, and grows when the holder types inside it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lock {
    /// The device that holds it. A device holds at most one lock at a time.
    pub replica: String,
    /// The holder's name, for the screen.
    pub owner: String,
    pub left: Option<ElementId>,
    pub right: Option<ElementId>,
    /// The holder's Lamport timestamp when claiming. If two people claim overlapping text
    /// at the same moment, the smaller `(claim, device)` wins, on every peer alike.
    pub claim: u64,
}

impl Lock {
    /// Does this claim come first, by the agreed rule?
    pub fn wins_over(&self, other: &Lock) -> bool {
        (self.claim, &self.replica) < (other.claim, &other.replica)
    }

    /// The borders as global indexes (tombstones counted): start-of-text is -1 and
    /// end-of-text is the length. `None` if a border is not in our copy (yet).
    fn bounds(&self, list: &IdList) -> Option<(i64, i64)> {
        let lo = match &self.left {
            None => -1,
            Some(id) => list.global_index(id)? as i64,
        };
        let hi = match &self.right {
            None => list.global_len() as i64,
            Some(id) => list.global_index(id)? as i64,
        };
        Some((lo, hi))
    }

    /// Would inserting right after `after` put text inside the locked stretch?
    pub fn covers_insert(&self, list: &IdList, after: Option<&ElementId>) -> bool {
        let Some((lo, hi)) = self.bounds(list) else {
            return false;
        };
        let p = match after {
            None => -1,
            Some(id) => match list.global_index(id) {
                Some(i) => i as i64,
                None => return false,
            },
        };
        lo <= p && p < hi
    }

    /// Would deleting `id` touch the locked stretch? The borders are outside it: deleting
    /// a border leaves a tombstone, which still marks the same place.
    pub fn covers_char(&self, list: &IdList, id: &ElementId) -> bool {
        match (self.bounds(list), list.global_index(id)) {
            (Some((lo, hi)), Some(p)) => lo < p as i64 && (p as i64) < hi,
            _ => false,
        }
    }

    /// Do two locks claim a common character? Each lock holds the characters strictly
    /// between its borders, `lo + 1` to `hi - 1`; two such stretches share one exactly when
    /// the later start is before the earlier end.
    pub fn overlaps(&self, other: &Lock, list: &IdList) -> bool {
        match (self.bounds(list), other.bounds(list)) {
            (Some((a_lo, a_hi)), Some((b_lo, b_hi))) => a_lo.max(b_lo) + 1 < a_hi.min(b_hi),
            _ => false,
        }
    }

    /// Where the locked text sits among the *visible* characters: how many visible
    /// characters come before it (the left border included), and how many are inside.
    /// Two counting walks in the tree, whatever the size of the document.
    pub fn visible_span(&self, list: &IdList) -> Option<(usize, usize)> {
        let (lo, hi) = self.bounds(list)?;
        let before = list.visible_below_global((lo + 1) as usize);
        let up_to_hi = list.visible_below_global(hi as usize);
        Some((before, up_to_hi - before))
    }
}

/// One place in the holder's private working copy of the locked text.
#[derive(Clone, Debug)]
enum Slot {
    /// A character that existed before the lock. It has an id that others know, so it can
    /// only be marked removed, never forgotten.
    Kept {
        id: ElementId,
        ch: char,
        removed: bool,
    },
    /// A character typed during the session. Nobody else knows it, so it has no id yet.
    New(char),
}

impl Slot {
    fn visible(&self) -> bool {
        !matches!(self, Slot::Kept { removed: true, .. })
    }

    fn ch(&self) -> char {
        match self {
            Slot::Kept { ch, .. } | Slot::New(ch) => *ch,
        }
    }
}

/// What a finished session turns into: the text to insert (each with the id it goes
/// after), the old characters to delete, and how many typed characters never left.
pub struct Finished {
    pub inserts: Vec<(Option<ElementId>, String)>,
    pub deletes: Vec<ElementId>,
    pub dropped: usize,
}

/// The lock holder's private editing of the locked text.
pub struct Session {
    pub lock: Lock,
    slots: Vec<Slot>,
    /// The cursor, as "how many visible slots are left of it".
    pub cursor: usize,
    /// How many characters were typed during the session (to report the saving).
    typed: usize,
}

impl Session {
    /// Start a session on `lock`, with a working copy of the locked text as it is in `list`.
    pub fn start(lock: Lock, list: &IdList, cursor: usize) -> Session {
        let (lo, hi) = lock.bounds(list).unwrap_or((-1, -1));
        let slots: Vec<Slot> = list
            .visible_between(lo, hi)
            .into_iter()
            .map(|(id, ch)| Slot::Kept {
                id,
                ch,
                removed: false,
            })
            .collect();
        let cursor = cursor.min(slots.len());
        Session {
            lock,
            slots,
            cursor,
            typed: 0,
        }
    }

    /// The locked text as the holder sees it now; also what others get as a preview.
    pub fn text(&self) -> String {
        self.slots
            .iter()
            .filter(|s| s.visible())
            .map(Slot::ch)
            .collect()
    }

    /// The number of visible characters in the locked text.
    pub fn len(&self) -> usize {
        self.slots.iter().filter(|s| s.visible()).count()
    }

    /// The index in `slots` of the visible slot number `visible` (0-based), or the end.
    fn slot_index(&self, visible: usize) -> usize {
        let mut seen = 0;
        for (i, slot) in self.slots.iter().enumerate() {
            if slot.visible() {
                if seen == visible {
                    return i;
                }
                seen += 1;
            }
        }
        self.slots.len()
    }

    pub fn type_char(&mut self, ch: char) {
        let index = self.slot_index(self.cursor);
        self.slots.insert(index, Slot::New(ch));
        self.cursor += 1;
        self.typed += 1;
    }

    /// Remove a slot: a new character simply disappears; an old one is marked removed.
    fn remove_slot(&mut self, index: usize) {
        match &mut self.slots[index] {
            Slot::New(_) => {
                self.slots.remove(index);
            }
            Slot::Kept { removed, .. } => *removed = true,
        }
    }

    /// Backspace. `false` at the start of the locked text: the border is not ours.
    pub fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        let index = self.slot_index(self.cursor - 1);
        self.remove_slot(index);
        self.cursor -= 1;
        true
    }

    /// Delete key. `false` at the end of the locked text.
    pub fn delete_forward(&mut self) -> bool {
        if self.cursor >= self.len() {
            return false;
        }
        let index = self.slot_index(self.cursor);
        self.remove_slot(index);
        true
    }

    pub fn left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn right(&mut self) {
        self.cursor = (self.cursor + 1).min(self.len());
    }

    pub fn home(&mut self) {
        self.cursor = 0;
    }

    pub fn end(&mut self) {
        self.cursor = self.len();
    }

    /// Turn the session into what has to be sent. Every stretch of new characters becomes
    /// one insert, anchored on the old character in front of it (removed or not: a
    /// tombstone is a fine anchor), or on the left border.
    pub fn finish(self) -> Finished {
        let mut inserts = Vec::new();
        let mut deletes = Vec::new();
        let mut anchor = self.lock.left.clone();
        let mut pending = String::new();
        let mut kept_new = 0;
        for slot in self.slots {
            match slot {
                Slot::New(ch) => {
                    pending.push(ch);
                    kept_new += 1;
                }
                Slot::Kept { id, removed, .. } => {
                    if !pending.is_empty() {
                        // `std::mem::take` moves the string out and leaves an empty one.
                        inserts.push((anchor.clone(), std::mem::take(&mut pending)));
                    }
                    if removed {
                        deletes.push(id.clone());
                    }
                    anchor = Some(id);
                }
            }
        }
        if !pending.is_empty() {
            inserts.push((anchor, pending));
        }
        Finished {
            inserts,
            deletes,
            dropped: self.typed - kept_new,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replica::Replica;

    /// A document "hello world" made by Ana, synced to Ben.
    fn hello_world() -> (Replica, Replica) {
        let mut ana = Replica::with_id("Ana", "aaaaaa");
        let mut ben = Replica::with_id("Ben", "bbbbbb");
        let op = ana.local_insert_text(None, "hello world");
        ben.receive(op);
        (ana, ben)
    }

    fn id(replica: &str, counter: u64) -> ElementId {
        ElementId {
            replica: replica.into(),
            counter,
        }
    }

    /// Ana's lock with radius 2 around a cursor after the "o" of "hello" (a:5): it covers
    /// "lo" and " w", between the borders "l" (a:3) and "o" (a:8).
    fn ana_lock(ana: &Replica) -> Lock {
        let (left, right) = ana.list().around(Some(&id("aaaaaa", 5)), 2);
        assert_eq!(
            (left.clone(), right.clone()),
            (Some(id("aaaaaa", 3)), Some(id("aaaaaa", 8)))
        );
        Lock {
            replica: "aaaaaa".into(),
            owner: "Ana".into(),
            left,
            right,
            claim: ana.lamport(),
        }
    }

    #[test]
    fn typing_and_deleting_in_a_session_sends_only_the_result() {
        let (mut ana, mut ben) = hello_world();
        let lock = ana_lock(&ana);
        // The cursor sits after "lo": 2 characters into the locked text "lo w".
        let mut session = Session::start(lock, ana.list(), 2);
        assert_eq!(session.text(), "lo w");
        // Type ",teh", delete "eh", type "he": the result is ",the".
        for ch in ",teh".chars() {
            session.type_char(ch);
        }
        session.backspace();
        session.backspace();
        session.type_char('h');
        session.type_char('e');
        assert_eq!(session.text(), "lo,the w");

        let finished = session.finish();
        assert_eq!(
            finished.inserts,
            vec![(Some(id("aaaaaa", 5)), ",the".to_string())]
        );
        assert!(finished.deletes.is_empty());
        assert_eq!(finished.dropped, 2); // "e" and "h" of "teh" never left

        // One op goes to Ben, and both copies agree.
        let (after, text) = &finished.inserts[0];
        let op = ana.local_insert_text(after.clone(), text);
        ben.receive(op);
        assert_eq!(ana.text(), "hello,the world");
        assert_eq!(ben.text(), ana.text());
    }

    #[test]
    fn removing_old_characters_still_sends_a_delete() {
        let (ana, _) = hello_world();
        let lock = ana_lock(&ana);
        let mut session = Session::start(lock, ana.list(), 2);
        session.backspace(); // "o"
        session.backspace(); // "l"
        assert!(!session.backspace()); // the border stays
        let finished = session.finish();
        assert!(finished.inserts.is_empty());
        assert_eq!(finished.deletes, vec![id("aaaaaa", 4), id("aaaaaa", 5)]);
    }

    #[test]
    fn a_lock_covers_its_stretch_but_not_its_borders() {
        let (ana, _) = hello_world();
        let list = ana.list();
        let lock = ana_lock(&ana);
        assert!(lock.covers_insert(list, Some(&id("aaaaaa", 3)))); // right after the left border
        assert!(lock.covers_insert(list, Some(&id("aaaaaa", 7)))); // after "w", the last inside
        assert!(!lock.covers_insert(list, Some(&id("aaaaaa", 8)))); // after the right border
        assert!(!lock.covers_insert(list, None)); // at the very start
        assert!(lock.covers_char(list, &id("aaaaaa", 4))); // "l", inside
        assert!(!lock.covers_char(list, &id("aaaaaa", 3))); // a border may go
        assert_eq!(lock.visible_span(list), Some((3, 4))); // "hel" before, "lo w" inside
    }

    #[test]
    fn the_radius_stops_at_the_ends_of_the_text() {
        let (ana, _) = hello_world();
        // Cursor at the very start, radius 3: nothing on the left, "hel" on the right.
        assert_eq!(ana.list().around(None, 3), (None, Some(id("aaaaaa", 4))));
        // Cursor at the very end: "rld" on the left, nothing on the right.
        assert_eq!(
            ana.list().around(Some(&id("aaaaaa", 11)), 3),
            (Some(id("aaaaaa", 8)), None)
        );
    }

    #[test]
    fn overlapping_claims_are_decided_the_same_way_everywhere() {
        let (ana, _) = hello_world();
        let mine = Lock {
            claim: 7,
            ..ana_lock(&ana)
        };
        let theirs = Lock {
            replica: "bbbbbb".into(),
            owner: "Ben".into(),
            ..mine.clone() // the remaining fields as in `mine`
        };
        assert!(mine.overlaps(&theirs, ana.list()));
        assert!(mine.wins_over(&theirs)); // same timestamp, "aaaaaa" < "bbbbbb"
        assert!(!theirs.wins_over(&mine));
        // A lock that ends where the other begins does not overlap it.
        let before = Lock {
            left: None,
            right: Some(id("aaaaaa", 4)),
            ..theirs
        };
        assert!(!mine.overlaps(&before, ana.list()));
    }
}

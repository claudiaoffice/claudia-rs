//! A session's locked text, and how its undo and redo keep their units (Taiga #1140, D3079): each unit as the slot
//! splices that take the locked text back, not as a copy of it, so that a paste of many words keeps its length once, not
//! once per word.

use serde::{Deserialize, Serialize};

use super::{Dot, Slot};

/// The locked text and cursor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct LockedText {
    pub(super) slots: Vec<Slot>,
    pub(super) cursor: usize,
}

impl LockedText {
    /// Leaves out the kept characters `here` refuses, the cursor staying between the same characters.
    pub(super) fn keep_only(&mut self, here: &impl Fn(Dot) -> bool) {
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

/// A slot splice: the slots `at..at + len` of the locked text become `slots`, and the cursor becomes `cursor`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct SlotSplice {
    pub(super) at: usize,
    pub(super) len: usize,
    pub(super) slots: Vec<Slot>,
    pub(super) cursor: usize,
}

/// An undo or redo unit of a lock session: the slot splices that take the locked text to the state it names, made last
/// to first.
pub(super) type SessionUnit = Vec<SlotSplice>;

impl SlotSplice {
    /// The splice that takes `from` to `to`: the slots between their common start and their common end.
    fn between(from: &LockedText, to: &LockedText) -> Self {
        let start = from
            .slots
            .iter()
            .zip(&to.slots)
            .take_while(|(one, other)| one == other)
            .count();
        let end = from.slots[start..]
            .iter()
            .rev()
            .zip(to.slots[start..].iter().rev())
            .take_while(|(one, other)| one == other)
            .count();
        Self {
            at: start,
            len: from.slots.len() - start - end,
            slots: to.slots[start..to.slots.len() - end].to_vec(),
            cursor: to.cursor,
        }
    }
}

impl LockedText {
    /// Makes `splice`. Returns the splice that takes it back.
    pub(super) fn apply(&mut self, splice: SlotSplice) -> SlotSplice {
        let len = splice.slots.len();
        let slots = self
            .slots
            .splice(splice.at..splice.at + splice.len, splice.slots)
            .collect();
        let back = SlotSplice {
            at: splice.at,
            len,
            slots,
            cursor: self.cursor,
        };
        self.cursor = splice.cursor;
        back
    }

    /// Makes the splices of `unit`, last to first. Returns the unit that takes them back.
    pub(super) fn take_back(&mut self, unit: SessionUnit) -> SessionUnit {
        unit.into_iter().rev().map(|splice| self.apply(splice)).collect()
    }
}

/// `units`, which lead back from `now` one after the other, the last first, made anew for the states with only the kept
/// characters `here` accepts: each the one splice between two such states. A unit left with nothing to splice still
/// brings back its cursor, and stays.
pub(super) fn kept_only(now: &LockedText, units: Vec<SessionUnit>, here: &impl Fn(Dot) -> bool) -> Vec<SessionUnit> {
    let mut state = now.clone();
    let mut after = now.clone();
    after.keep_only(here);
    let mut kept: Vec<SessionUnit> = units
        .into_iter()
        .rev()
        .map(|unit| {
            state.take_back(unit);
            let mut before = state.clone();
            before.keep_only(here);
            let splice = SlotSplice::between(&after, &before);
            after = before;
            vec![splice]
        })
        .collect();
    kept.reverse();
    kept
}

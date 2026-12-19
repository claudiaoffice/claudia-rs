//! How a session's undo and redo keep its units (Taiga #1140, D3079): each unit as the changes that take the locked text
//! back, not as a copy of it, so that a paste of many words keeps its length once, not once per word.

use serde::{Deserialize, Serialize};

use super::{LockedText, Slot};

/// One change to the locked text: the slots `at..at + len` become `slots`, and the cursor becomes `cursor`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Change {
    pub(super) at: usize,
    pub(super) len: usize,
    pub(super) slots: Vec<Slot>,
    pub(super) cursor: usize,
}

/// An undo or redo unit: the changes that take the locked text to the state it names, made last to first.
pub(super) type Unit = Vec<Change>;

impl Change {
    /// The change that takes `from` to `to`: the slots between their common start and their common end.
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
    /// Makes `change`. Returns the change that takes it back.
    pub(super) fn apply(&mut self, change: Change) -> Change {
        let len = change.slots.len();
        let slots = self
            .slots
            .splice(change.at..change.at + change.len, change.slots)
            .collect();
        let back = Change {
            at: change.at,
            len,
            slots,
            cursor: self.cursor,
        };
        self.cursor = change.cursor;
        back
    }

    /// Makes the changes of `unit`, last to first. Returns the unit that takes them back.
    pub(super) fn take_back(&mut self, unit: Unit) -> Unit {
        unit.into_iter().rev().map(|change| self.apply(change)).collect()
    }
}

/// `units`, which lead back from `now` one after the other, the last first, made anew for the states with only the kept
/// characters `here` accepts: each the one change between two such states. A unit left with nothing to change still
/// brings back its cursor, and stays.
pub(super) fn kept_only(now: &LockedText, units: Vec<Unit>, here: &impl Fn(super::Dot) -> bool) -> Vec<Unit> {
    let mut state = now.clone();
    let mut after = now.clone();
    after.keep_only(here);
    let mut kept: Vec<Unit> = units
        .into_iter()
        .rev()
        .map(|unit| {
            state.take_back(unit);
            let mut before = state.clone();
            before.keep_only(here);
            let change = Change::between(&after, &before);
            after = before;
            vec![change]
        })
        .collect();
    kept.reverse();
    kept
}

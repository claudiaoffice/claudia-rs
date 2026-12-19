//! A session's locked text, and how its undo and redo keep their session units (D3079): each unit as the slot splices
//! that take the locked text back, not as a copy of it, so that a paste of many words keeps its length once, not once
//! per word.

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

/// A session unit, what one undo or redo brings back within a lock session: the slot splices that take the locked
/// text to the state it names, made last to first.
pub(super) type SessionUnit = Vec<SlotSplice>;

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

/// Where a kept character stands in a state of the locked text, and whether it is removed there. Every state holds the
/// same kept characters, in the same order, since a keystroke never adds, takes away or moves one.
struct KeptPlace {
    id: Dot,
    at: usize,
    removed: bool,
    /// Whether `keep_only` leaves it out.
    left_out: bool,
}

/// `units`, which lead back from `now` one after the other, the last first, made for the states with only the kept
/// characters `here` accepts, as [`LockedText::keep_only`] leaves them. Each splice is shifted by the kept characters
/// left out before and within it, followed from state to state, rather than each state being brought back: the work
/// grows with the splices times the kept characters, not with the units times the length.
pub(super) fn kept_only(
    now: &LockedText,
    mut units: Vec<SessionUnit>,
    here: &impl Fn(Dot) -> bool,
) -> Vec<SessionUnit> {
    let mut kept: Vec<KeptPlace> = now
        .slots
        .iter()
        .enumerate()
        .filter_map(|(at, slot)| match *slot {
            Slot::Kept { id, removed, .. } => Some(KeptPlace {
                id,
                at,
                removed,
                left_out: !here(id),
            }),
            Slot::New { .. } => None,
        })
        .collect();
    for splice in units.iter_mut().rev().flat_map(|unit| unit.iter_mut().rev()) {
        splice.keep_only(&mut kept, here);
    }
    units
}

impl SlotSplice {
    /// Leaves out of the splice the kept characters `here` refuses, as [`LockedText::keep_only`] leaves them out of the
    /// states before and after it. `kept` says where each kept character stands in the state the splice is made in, and
    /// then where it stands in the state it makes.
    fn keep_only(&mut self, kept: &mut [KeptPlace], here: &impl Fn(Dot) -> bool) {
        let end = self.at + self.len;
        let before = kept.iter().filter(|place| place.left_out && place.at < self.at).count();
        let within = kept
            .iter()
            .filter(|place| place.left_out && (self.at..end).contains(&place.at))
            .count();
        for place in kept.iter_mut() {
            if place.at >= end {
                place.at = place.at - self.len + self.slots.len();
            } else if place.at >= self.at
                && let Some((offset, slot)) = self.slots.iter().enumerate().find(|(_, slot)| slot.names(place.id))
            {
                place.at = self.at + offset;
                place.removed = !slot.is_visible();
            }
        }
        // A visible character left out before the cursor's slot no longer counts: one whose visible index, its place
        // less the removed characters before it, is below the cursor. `kept` stands in the order of the text.
        let before_cursor = kept
            .iter()
            .enumerate()
            .filter(|&(index, place)| {
                let removed_before = kept[..index].iter().filter(|other| other.removed).count();
                place.left_out && !place.removed && place.at - removed_before < self.cursor
            })
            .count();
        self.at -= before;
        self.len -= within;
        self.slots.retain(|slot| slot.kept_by(here));
        self.cursor -= before_cursor;
    }
}

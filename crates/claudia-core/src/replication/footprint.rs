//! Footprints (D3030): the kernel's one vocabulary of conflict.

use std::collections::BTreeSet;

use super::{Dot, DotRange, Key, Primitive, Primitives, Value};

/// What a step touches, by id, computed from its primitives alone (D3030). Crossed removals (D3036), undo (D3031),
/// locks and pending steps (P2P design, decision 25) use it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Footprint {
    /// The registers it sets.
    pub sets: BTreeSet<Key>,
    /// The things whose sequences and registers it changes: the thing of each primitive's key.
    pub writes: BTreeSet<Dot>,
    /// The things it names as values, which it needs to exist: a parent, a style, a layout.
    pub needs: BTreeSet<Dot>,
    /// The ids it removes from id lists, such as rows. Deleted characters are not removals (D3034).
    pub removes: Vec<DotRange>,
    /// The characters and ids of sequences it changes at: the one each insert goes after, and those it deletes or
    /// revives. Only locks read them: a step whose writes meet held ids is held (D3030).
    pub places: Vec<DotRange>,
}

impl Footprint {
    /// The footprint of `primitives`.
    #[must_use]
    pub fn of(primitives: &Primitives) -> Self {
        let mut footprint = Self::default();
        for primitive in &primitives.0 {
            let (Primitive::Insert { sequence: key, .. }
            | Primitive::InsertIds { sequence: key, .. }
            | Primitive::Delete { sequence: key, .. }
            | Primitive::DeleteIds { sequence: key, .. }
            | Primitive::Revive { sequence: key, .. }
            | Primitive::ReviveIds { sequence: key, .. }
            | Primitive::Set { register: key, .. }) = primitive;
            footprint.writes.extend(key.thing);
            match primitive {
                Primitive::Insert { after, .. } | Primitive::InsertIds { after, .. } => {
                    footprint.places.extend(after.map(DotRange::of));
                }
                Primitive::Delete { ranges, .. }
                | Primitive::Revive { ranges, .. }
                | Primitive::ReviveIds { ranges, .. } => {
                    footprint.places.extend(ranges);
                }
                Primitive::DeleteIds { ranges, .. } => footprint.removes.extend(ranges),
                Primitive::Set { register, value, .. } => {
                    footprint.sets.insert(register.clone());
                    if let Some(Value::Id(thing)) = value {
                        footprint.needs.insert(*thing);
                    }
                }
            }
        }
        footprint
    }

    /// Whether it meets the ids of `held` (D3030): whether a step with it touches a part held by a lock. It meets
    /// what it writes in, names, removes, inserts after, deletes or revives. An insert at the very start of a sequence
    /// goes after no id, so it meets only a lock on the thing whose sequence it is.
    #[must_use]
    pub fn meets(&self, held: &[DotRange]) -> bool {
        let single = self.writes.iter().chain(&self.needs).map(|&thing| DotRange::of(thing));
        single
            .chain(self.removes.iter().copied())
            .chain(self.places.iter().copied())
            .any(|touched| held.iter().any(|&range| range.overlaps(touched)))
    }

    /// Whether `dot` is among the ids it removes.
    #[must_use]
    pub fn removes_thing(&self, dot: Dot) -> bool {
        self.removes
            .iter()
            .any(|range| range.opening == dot.opening && (range.first..=range.last).contains(&dot.counter))
    }

    /// The things it writes or needs and does not remove itself: those a removal made at once would cross (D3036).
    pub fn uses(&self) -> impl Iterator<Item = Dot> + '_ {
        self.writes
            .iter()
            .chain(&self.needs)
            .copied()
            .filter(|&thing| !self.removes_thing(thing))
    }

    /// Whether this footprint's removals cross `other`'s work: whether it removes a thing `other` uses (D3036).
    #[must_use]
    pub fn crosses(&self, other: &Self) -> bool {
        other.uses().any(|thing| self.removes_thing(thing))
    }

    /// How an undo with this footprint would meet `theirs`, the footprint of a colleague's step it had not seen
    /// (D3030, D3031): `None` when it would not, and the undo may be made. Characters never meet: an undo deletes
    /// only the characters its step inserted and revives only its own deletes, and a character stays hidden while any
    /// delete of it stands.
    #[must_use]
    pub fn overlap(&self, theirs: &Self) -> Option<Overlap> {
        if !self.sets.is_disjoint(&theirs.sets) {
            Some(Overlap::Wrote)
        } else if self.crosses(theirs) {
            Some(Overlap::RemovesUsed)
        } else if theirs.crosses(self) {
            Some(Overlap::UsesRemoved)
        } else {
            None
        }
    }
}

/// How an undo meets a colleague's step it had not seen, so that it is refused (D3031).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlap {
    /// Both set one register: the undo would overwrite their value.
    Wrote,
    /// The undo removes a thing they wrote in or named.
    RemovesUsed,
    /// They removed a thing the undo writes in or names.
    UsesRemoved,
}

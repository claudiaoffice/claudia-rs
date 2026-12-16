//! Footprints (D3030): the kernel's one vocabulary of conflict.

use std::collections::BTreeSet;

use super::{Dot, DotRange, Primitive, Primitives, Value};

/// What a step touches, by id, computed from its primitives alone (D3030). Crossed removals are its first use
/// (D3036); locks, pending steps and undo come next.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Footprint {
    /// The things whose containers it changes: the thing of each primitive's key.
    pub writes: BTreeSet<Dot>,
    /// The things it names as values, which it needs to exist: a parent, a style, a layout.
    pub needs: BTreeSet<Dot>,
    /// The ids it removes from id lists, such as rows. Deleted characters are not removals (D3034).
    pub removes: Vec<DotRange>,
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
                Primitive::DeleteIds { ranges, .. } => footprint.removes.extend(ranges),
                Primitive::Set {
                    value: Some(Value::Id(thing)),
                    ..
                } => {
                    footprint.needs.insert(*thing);
                }
                _ => {}
            }
        }
        footprint
    }

    /// Whether `dot` is among the ids it removes.
    #[must_use]
    pub fn removes_thing(&self, dot: Dot) -> bool {
        self.removes
            .iter()
            .any(|range| range.device == dot.device && (range.first..=range.last).contains(&dot.counter))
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
}

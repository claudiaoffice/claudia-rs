//! Version vectors: how far a replica has the steps of each device (D3029).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{DeviceId, Dot};

/// For each device, the last counter a replica has of it, and so every counter before it as well: the steps of a
/// device always arrive in the order of their counters. A device the vector does not name is at 0. Computed by a
/// history for sync and checkpoints, never carried by a step (D3029).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionVector(BTreeMap<DeviceId, u64>);

impl VersionVector {
    /// The last counter of `device` that is here, 0 if none is.
    #[must_use]
    pub fn last(&self, device: DeviceId) -> u64 {
        self.0.get(&device).copied().unwrap_or(0)
    }

    /// Whether the thing named `dot` is here.
    #[must_use]
    pub fn contains(&self, dot: Dot) -> bool {
        dot.counter <= self.last(dot.device)
    }

    /// Whether everything `other` has is here.
    #[must_use]
    pub fn includes(&self, other: &Self) -> bool {
        other.0.iter().all(|(&device, &last)| self.last(device) >= last)
    }

    /// Takes in that everything `other` has is here too.
    pub(crate) fn join(&mut self, other: &Self) {
        for (&device, &last) in &other.0 {
            let here = self.0.entry(device).or_default();
            *here = (*here).max(last);
        }
    }

    /// Takes in that every counter of `last`'s device up to `last` is here.
    pub(crate) fn advance_to(&mut self, last: Dot) {
        self.0.insert(last.device, last.counter);
    }
}

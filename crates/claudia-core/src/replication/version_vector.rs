//! Version vectors: how far a replica has the steps of each opening (D3029).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Dot, OpeningId};

/// For each opening, the last counter a replica has of it, and so every counter before it as well: the steps of an
/// opening always arrive in the order of their counters. An opening the vector does not name is at 0. Computed by a
/// history for sync and checkpoints, never carried by a step (D3029).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionVector(BTreeMap<OpeningId, u64>);

impl VersionVector {
    /// The last counter of `opening` that is here, 0 if none is.
    #[must_use]
    pub fn last(&self, opening: OpeningId) -> u64 {
        self.0.get(&opening).copied().unwrap_or(0)
    }

    /// Whether the thing named `dot` is here.
    #[must_use]
    pub fn contains(&self, dot: Dot) -> bool {
        dot.counter <= self.last(dot.opening)
    }

    /// Whether everything `other` has is here.
    #[must_use]
    pub fn includes(&self, other: &Self) -> bool {
        other.0.iter().all(|(&opening, &last)| self.last(opening) >= last)
    }

    /// The sum of its counters: greater than that of every other version vector it includes.
    #[must_use]
    pub fn total(&self) -> u128 {
        self.0.values().copied().map(u128::from).sum()
    }

    /// The last thing that is here of each opening.
    pub fn lasts(&self) -> impl Iterator<Item = Dot> + '_ {
        self.0.iter().map(|(&opening, &counter)| Dot { opening, counter })
    }

    /// Takes in that everything `other` has is here too.
    pub fn join(&mut self, other: &Self) {
        for (&opening, &last) in &other.0 {
            let here = self.0.entry(opening).or_default();
            *here = (*here).max(last);
        }
    }

    /// Takes in that every counter of `last`'s opening up to `last` is here.
    pub(crate) fn advance_to(&mut self, last: Dot) {
        self.0.insert(last.opening, last.counter);
    }

    /// Nothing of `opening` is here any more.
    pub(crate) fn forget(&mut self, opening: OpeningId) {
        self.0.remove(&opening);
    }
}

impl FromIterator<Dot> for VersionVector {
    /// That of who has everything up to each of `lasts`; of two of one opening, the later one counts.
    fn from_iter<T: IntoIterator<Item = Dot>>(lasts: T) -> Self {
        let mut vector = Self::default();
        for last in lasts {
            vector.advance_to(last);
        }
        vector
    }
}

#[cfg(test)]
mod tests {
    use super::VersionVector;
    use crate::replication::{Dot, OpeningId};

    #[test]
    fn a_vector_is_made_again_of_the_last_of_each_opening() {
        let last = |opening, counter| Dot {
            opening: OpeningId::from_random(opening),
            counter,
        };
        let vector: VersionVector = [last(1, 2), last(2, 3), last(1, 5)].into_iter().collect();
        assert_eq!(vector.lasts().collect::<Vec<_>>(), [last(1, 5), last(2, 3)]);
        assert_eq!(vector.lasts().collect::<VersionVector>(), vector);
    }

    #[test]
    fn the_total_adds_up_every_openings_last_counter_and_does_not_overflow() {
        let mut vector = VersionVector::default();
        assert_eq!(vector.total(), 0);
        for (opening, counter) in [(1, 2), (2, 3), (3, u64::MAX)] {
            let opening = OpeningId::from_random(opening);
            vector.advance_to(Dot { opening, counter });
        }
        assert_eq!(vector.total(), u128::from(u64::MAX) + 5);
    }
}

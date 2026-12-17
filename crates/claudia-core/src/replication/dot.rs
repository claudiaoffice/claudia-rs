//! The one kind of id (D3024, D3074).

use serde::{Deserialize, Serialize};

/// The id of one opening of a replica: 64 random bits, drawn anew every time a replica is opened and never used again
/// (D3074), so that a copied file or a store restored from a backup cannot give one id to two steps, and a device
/// cannot be followed from one document to the next (D3024). The kernel makes no randomness of its own; the host
/// draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct OpeningId(u64);

impl OpeningId {
    /// The opening id made of `random`, the 64 random bits the host drew for this opening.
    #[must_use]
    pub const fn from_random(random: u64) -> Self {
        Self(random)
    }

    /// The opening id as 8 bytes, the most significant first, so that they sort as the number does.
    #[must_use]
    pub const fn to_bytes(self) -> [u8; 8] {
        self.0.to_be_bytes()
    }
}

/// The one kind of id in a document (D3024): the opening that made a thing and a counter in that opening. Characters,
/// paragraph breaks, objects and steps are all named by dots. The counters of an opening go 1, 2, 3, … without gaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Dot {
    /// The opening that made it.
    pub opening: OpeningId,
    /// Its counter in that opening, from 1.
    pub counter: u64,
}

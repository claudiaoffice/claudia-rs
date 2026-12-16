//! The one kind of id (D3024).

use serde::{Deserialize, Serialize};

/// The id of one device in one document: 64 random bits, made per device **and** document, so that a device cannot
/// be followed from one document to the next (D3024). The kernel makes no randomness of its own; the host draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct DeviceId(u64);

impl DeviceId {
    /// The device id made of `random`, the 64 random bits the host drew for this device and document.
    #[must_use]
    pub const fn from_random(random: u64) -> Self {
        Self(random)
    }

    /// The device id as 8 bytes, the most significant first, so that they sort as the number does.
    #[must_use]
    pub const fn to_bytes(self) -> [u8; 8] {
        self.0.to_be_bytes()
    }
}

/// The one kind of id in a document (D3024): the device that made a thing and a counter on that device. Characters,
/// paragraph markers, objects and steps are all named by dots. The counters of a device go 1, 2, 3, … without gaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Dot {
    /// The device that made it.
    pub device: DeviceId,
    /// Its counter on that device, from 1.
    pub counter: u64,
}

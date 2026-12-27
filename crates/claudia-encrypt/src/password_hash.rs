//! Argon2id (RFC 9106), which makes trying passwords slow (D3192), and what it costs.

use argon2::{Algorithm, Argon2, ParamsBuilder, Version};
use zeroize::Zeroizing;

use crate::Error;

/// What Argon2id costs. It stands in every key slot, in the clear, as whoever opens the slot has to pay the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PasswordCost {
    /// Memory, in KiB.
    memory: u32,
    /// Passes over that memory.
    passes: u32,
    /// Lanes, which could be worked on side by side.
    lanes: u32,
}

/// Whether this build takes [`PasswordCost::cheap`]: only one with debug assertions, never a release (D3201).
const TAKES_CHEAP: bool = cfg!(debug_assertions);

/// The most memory a cost may ask for, in KiB: 1 GiB (D3192).
const MOST_MEMORY: u32 = 1024 * 1024;

/// The most passes a cost may ask for (D3192).
const MOST_PASSES: u32 = 10;

impl PasswordCost {
    /// Version 1's cost (D3192): 256 MiB, 3 passes, 4 lanes. Every document gets it.
    pub const VERSION_1: Self = Self {
        memory: 256 * 1024,
        passes: 3,
        lanes: 4,
    };

    /// What the recovery key's slot names, as it is opened without Argon2id. It is never taken for a password.
    pub(crate) const NONE: Self = Self {
        memory: 0,
        passes: 0,
        lanes: 0,
    };

    /// The least Argon2id allows with version 1's lanes: anybody can try passwords at it, so it is for tests only. A
    /// release build has no such function, and takes no slot made with it.
    #[cfg(debug_assertions)]
    #[must_use]
    pub const fn cheap() -> Self {
        CHEAP
    }

    /// How many bytes a cost has in a key slot.
    pub(crate) const BYTES: usize = 12;

    /// The cost as it stands in a key slot.
    pub(crate) fn to_bytes(self) -> [u8; Self::BYTES] {
        let mut bytes = [0; Self::BYTES];
        for (part, number) in bytes.chunks_mut(4).zip([self.memory, self.passes, self.lanes]) {
            part.copy_from_slice(&number.to_be_bytes());
        }
        bytes
    }

    /// The cost a key slot names in `bytes`; `None` for one this build does not take.
    pub(crate) fn of_bytes(bytes: &[u8; Self::BYTES]) -> Option<Self> {
        let number = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        let cost = Self {
            memory: number(0),
            passes: number(4),
            lanes: number(8),
        };
        cost.is_taken(TAKES_CHEAP).then_some(cost)
    }

    /// Whether the cost is at least version 1's and at most what a file may ask for (D3192), or, if `cheap_too`, the
    /// tests' cheap one. A lower one is refused, as somebody could change it in a copy to have the next slot made weak.
    fn is_taken(self, cheap_too: bool) -> bool {
        let least = Self::VERSION_1;
        let within = (least.memory..=MOST_MEMORY).contains(&self.memory)
            && (least.passes..=MOST_PASSES).contains(&self.passes)
            && self.lanes == least.lanes;
        within || (cheap_too && self == CHEAP)
    }
}

/// The tests' cost: the least memory Argon2id allows with 4 lanes, once over it.
const CHEAP: PasswordCost = PasswordCost {
    memory: 32,
    passes: 1,
    lanes: 4,
};

/// What Argon2id makes of `password` and `salt` at `cost`. Slow on purpose: about half a second at version 1's cost, so
/// run it where it holds up nothing else (coding standards §14).
///
/// # Errors
///
/// When there is not enough memory.
pub(crate) fn hash(password: &[u8], salt: &[u8; 32], cost: PasswordCost) -> Result<Zeroizing<[u8; 32]>, Error> {
    let params = ParamsBuilder::new()
        .m_cost(cost.memory)
        .t_cost(cost.passes)
        .p_cost(cost.lanes)
        .build()
        .map_err(|_| Error::PasswordCost)?;
    let mut hash = Zeroizing::new([0; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password, salt, hash.as_mut())
        .map_err(|_| Error::System)?;
    Ok(hash)
}

#[cfg(test)]
mod tests {
    use argon2::AssociatedData;

    use super::*;
    use crate::hex::unhex;

    /// RFC 9106, 5.3.
    #[test]
    fn argon2id_gives_its_standards_vector() {
        let params = ParamsBuilder::new()
            .m_cost(32)
            .t_cost(3)
            .p_cost(4)
            .data(AssociatedData::new(&[4; 12]).unwrap())
            .build()
            .unwrap();
        let argon2 = Argon2::new_with_secret(&[3; 8], Algorithm::Argon2id, Version::V0x13, params).unwrap();
        let mut hash = [0; 32];
        argon2.hash_password_into(&[1; 32], &[2; 16], &mut hash).unwrap();
        assert_eq!(
            hash.to_vec(),
            unhex("0d640df58d78766c08c037a34a8b53c9d01ef0452d75b65eb52520e96b01e659")
        );
    }

    /// D3192's numbers, and that they reach Argon2id: the value was worked out apart from this code, by the reference
    /// implementation.
    #[test]
    fn version_1_costs_256_mebibytes_three_passes_and_four_lanes() {
        assert_eq!(
            PasswordCost::VERSION_1,
            PasswordCost {
                memory: 262_144,
                passes: 3,
                lanes: 4
            }
        );
        assert_eq!(PasswordCost::cheap(), CHEAP);
        assert_eq!(
            hash(b"claudia", &[7; 32], PasswordCost::VERSION_1).unwrap().to_vec(),
            unhex("d4cf089c5c5babdd6ce03d790b19f2ede8aa91c54388bee05366c60eb8cc3618")
        );
    }

    #[test]
    fn a_cost_is_taken_from_version_1s_up_to_a_gibibyte_and_ten_passes() {
        let taken = |memory, passes, lanes| PasswordCost { memory, passes, lanes }.is_taken(false);
        assert!(taken(262_144, 3, 4));
        assert!(taken(1_048_576, 10, 4));
        assert!(!taken(262_143, 3, 4));
        assert!(!taken(262_144, 2, 4));
        assert!(!taken(1_048_577, 3, 4));
        assert!(!taken(262_144, 11, 4));
        assert!(!taken(262_144, 3, 3));
        assert!(!taken(262_144, 3, 5));
    }

    /// Must not break: E18.14. The key risk of the tests' cheap cost: that a release takes it for a real document.
    #[test]
    fn must_not_break_the_cheap_cost_is_taken_only_where_the_build_says_so() {
        assert!(CHEAP.is_taken(true));
        assert!(!CHEAP.is_taken(false));
        let dearer = PasswordCost { passes: 2, ..CHEAP };
        assert!(!dearer.is_taken(true), "no other weak cost either");
        assert_eq!(PasswordCost::of_bytes(&CHEAP.to_bytes()), Some(CHEAP));
        assert_eq!(PasswordCost::of_bytes(&dearer.to_bytes()), None);
    }

    #[test]
    fn a_cost_comes_back_from_its_bytes() {
        let bytes = PasswordCost::VERSION_1.to_bytes();
        assert_eq!(bytes, [0, 4, 0, 0, 0, 0, 0, 3, 0, 0, 0, 4]);
        assert_eq!(PasswordCost::of_bytes(&bytes), Some(PasswordCost::VERSION_1));
    }

    #[test]
    fn password_salt_and_cost_each_change_the_hash() {
        let hash = |password: &[u8], salt, cost| *hash(password, &[salt; 32], cost).unwrap();
        let first = hash(b"one", 1, CHEAP);
        assert_eq!(first, hash(b"one", 1, CHEAP));
        assert_ne!(first, hash(b"two", 1, CHEAP));
        assert_ne!(first, hash(b"one", 2, CHEAP));
        assert_ne!(first, hash(b"one", 1, PasswordCost { passes: 2, ..CHEAP }));
        assert_ne!(first, hash(b"one", 1, PasswordCost { memory: 40, ..CHEAP }));
    }
}

//! The one kind of id (D3024, D3074).

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The id of one opening of a replica: 128 bits that no other opening has (D3074, D3196), drawn anew every time a replica is
/// opened and never used again, so that a copied file or a store restored from a backup cannot give one id to two steps, and a
/// device cannot be followed from one document to the next (D3024). The kernel makes no randomness of its own; the host draws it.
///
/// So many bits because an opening will be named by the hash of its public key (D3196): with 64, somebody could look for a key that
/// has another's id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OpeningId([u8; Self::LENGTH]);

impl OpeningId {
    /// How many bytes it has.
    pub const LENGTH: usize = 16;

    /// The opening id made of `random`, the 128 random bits the host drew for this opening.
    #[must_use]
    pub const fn from_random(random: u128) -> Self {
        Self(random.to_be_bytes())
    }

    /// The opening id that is `bytes`.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; Self::LENGTH]) -> Self {
        Self(bytes)
    }

    /// Its bytes.
    #[must_use]
    pub const fn to_bytes(self) -> [u8; Self::LENGTH] {
        self.0
    }
}

impl std::fmt::LowerHex for OpeningId {
    /// All of its digits, two for each byte: the one way a file, an address and a window write it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:032x}", u128::from_be_bytes(self.0))
    }
}

impl std::str::FromStr for OpeningId {
    type Err = NotAnOpeningId;

    /// Reads what [`LowerHex`](std::fmt::LowerHex) writes, and nothing else.
    fn from_str(digits: &str) -> Result<Self, NotAnOpeningId> {
        let is_digit = |digit: u8| matches!(digit, b'0'..=b'9' | b'a'..=b'f');
        if digits.len() != 2 * Self::LENGTH || !digits.bytes().all(is_digit) {
            return Err(NotAnOpeningId);
        }
        u128::from_str_radix(digits, 16)
            .map(Self::from_random)
            .map_err(|_| NotAnOpeningId)
    }
}

impl Serialize for OpeningId {
    /// Its bytes as they are, or in a text format its digits, which can be the key of a map there.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if serializer.is_human_readable() {
            serializer.collect_str(&format_args!("{self:x}"))
        } else {
            self.0.serialize(serializer)
        }
    }
}

impl<'de> Deserialize<'de> for OpeningId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        if deserializer.is_human_readable() {
            let digits = String::deserialize(deserializer)?;
            digits
                .parse()
                .map_err(|_| D::Error::custom("not an opening id of 32 hexadecimal digits"))
        } else {
            Deserialize::deserialize(deserializer).map(Self)
        }
    }
}

/// A text that is no opening id: not 32 lowercase hexadecimal digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotAnOpeningId;

/// The one kind of id in a document (D3024): the opening that made a thing and a counter in that opening. Characters,
/// paragraph breaks, objects and steps are all named by dots. The counters of an opening go 1, 2, 3, … without gaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Dot {
    /// The opening that made it.
    pub opening: OpeningId,
    /// Its counter in that opening, from 1.
    pub counter: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opening_id_has_one_text_of_32_digits() {
        let id = OpeningId::from_random(0x3f9a_0c1d_2e4b_5a69_0000_0000_0000_00ab);
        let text = "3f9a0c1d2e4b5a6900000000000000ab";
        assert_eq!((format!("{id:x}"), text.parse()), (text.to_owned(), Ok(id)));
        assert_eq!(OpeningId::from_bytes(id.to_bytes()), id);
        let others = [
            "",
            "3f9a0c1d2e4b5a69",
            &text[1..],
            &format!("0{text}"),
            &text.to_uppercase(),
            &text.replace("3f", "+3"),
            &text.replace("3f", "ä"),
        ];
        for other in others {
            assert_eq!(other.parse::<OpeningId>(), Err(NotAnOpeningId), "{other}");
        }
    }

    #[test]
    fn an_opening_id_is_16_bytes_in_a_step_and_its_digits_in_json() {
        let id = OpeningId::from_random(0xab);
        let bytes = postcard::to_allocvec(&id).unwrap();
        assert_eq!(bytes, id.to_bytes());
        assert_eq!(postcard::from_bytes::<OpeningId>(&bytes), Ok(id));
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, "\"000000000000000000000000000000ab\"");
        assert_eq!(serde_json::from_str::<OpeningId>(&json).unwrap(), id);
        let refused = serde_json::from_str::<OpeningId>("\"ab\"").unwrap_err();
        assert!(refused.to_string().contains("not an opening id"), "{refused}");
    }

    #[test]
    fn opening_ids_sort_as_their_numbers_do() {
        let of = OpeningId::from_random;
        assert!(of(1) < of(1 << 64) && of(1 << 64) < of(u128::MAX) && of(0x00ff) < of(0x0100));
    }
}

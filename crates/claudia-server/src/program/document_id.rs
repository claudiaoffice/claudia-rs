//! A document's id as its folder and the URLs people share write it (D3110, agreed with the owner on 2026-12-19,
//! Taiga #1046): the dot of the document's creating step (D3055), as 16 lowercase hexadecimal digits of its opening,
//! `-`, and its counter in lowercase hexadecimal without leading zeros, as `3f9a0c1d2e4b5a69-1`.

use std::fmt;
use std::str::FromStr;

use claudia_core::replication::{Dot, OpeningId};

use crate::Error;

/// How many hexadecimal digits the opening is written with: all of its 64 bits.
const OPENING_DIGITS: usize = 16;

/// A document's id: its creating step's dot (D3055), which every replica of the document has first. It has one
/// string, and every other string is refused, so that a document has one folder and is asked for by one name (D3086,
/// D3161).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DocumentId(Dot);

impl DocumentId {
    /// The id of the document whose creating step is `creating_step`.
    #[must_use]
    pub const fn of_creating_step(creating_step: Dot) -> Self {
        Self(creating_step)
    }

    /// The dot of the document's creating step.
    #[must_use]
    pub const fn creating_step(self) -> Dot {
        self.0
    }
}

impl fmt::Display for DocumentId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        DotText(self.0).fmt(formatter)
    }
}

/// A dot written as D3110 writes one, the one string of a dot wherever the program writes it as a string: a document's
/// id, and protocol 4's step and branch ids (D3130).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DotText(pub(crate) Dot);

impl fmt::Display for DotText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let opening = u64::from_be_bytes(self.0.opening.to_bytes());
        write!(formatter, "{opening:016x}-{:x}", self.0.counter)
    }
}

impl FromStr for DocumentId {
    type Err = Error;

    /// Reads the id's one string: anything else, such as capitals, leading zeros or a counter of 0, is refused.
    fn from_str(id: &str) -> Result<Self, Error> {
        let (opening, counter) = id.split_once('-').ok_or(Error::NotADocumentId)?;
        let canonical_counter = !counter.starts_with('0');
        if opening.len() != OPENING_DIGITS || !canonical_counter {
            return Err(Error::NotADocumentId);
        }
        Ok(Self(Dot {
            opening: OpeningId::from_random(hexadecimal(opening)?),
            counter: hexadecimal(counter)?,
        }))
    }
}

/// The number `digits` writes in lowercase hexadecimal; nothing else, not even a sign, which `from_str_radix` takes.
fn hexadecimal(digits: &str) -> Result<u64, Error> {
    let lowercase = |digit: u8| digit.is_ascii_digit() || (b'a'..=b'f').contains(&digit);
    if digits.is_empty() || !digits.bytes().all(lowercase) {
        return Err(Error::NotADocumentId);
    }
    u64::from_str_radix(digits, 16).map_err(|_| Error::NotADocumentId)
}

//! Reading bytes that came from anywhere: what is too short or has something left over is none.

use claudia_core::storage::PeopleRecordId;
use serde::Serialize;
use serde::de::DeserializeOwned;
use zeroize::Zeroizing;

/// What is left to read.
pub(super) struct Reading<'a>(pub(super) &'a [u8]);

impl<'a> Reading<'a> {
    /// The next `N` bytes.
    pub(super) fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (&array, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(array)
    }

    /// The next `length` bytes.
    pub(super) fn bytes(&mut self, length: usize) -> Option<&'a [u8]> {
        let (bytes, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(bytes)
    }

    /// The next byte, which has to be `expected`.
    pub(super) fn exactly(&mut self, expected: u8) -> Option<()> {
        let [byte] = self.array()?;
        (byte == expected).then_some(())
    }

    /// A number of four bytes, as a length.
    pub(super) fn length(&mut self) -> Option<usize> {
        usize::try_from(u32::from_be_bytes(self.array()?)).ok()
    }

    /// A number of two bytes, as how many things follow.
    pub(super) fn count(&mut self) -> Option<usize> {
        Some(usize::from(u16::from_be_bytes(self.array()?)))
    }

    /// The id of a people record.
    pub(super) fn record_id(&mut self) -> Option<PeopleRecordId> {
        self.array().map(PeopleRecordId)
    }

    /// That nothing is left.
    pub(super) fn end(&self) -> Option<()> {
        self.0.is_empty().then_some(())
    }
}

/// `value` in `postcard`, to be sealed: wiped from memory once it was.
pub(super) fn encoded(value: &impl Serialize) -> Zeroizing<Vec<u8>> {
    // Numbers, strings and lists of them in memory always serialise.
    Zeroizing::new(postcard::to_allocvec(value).unwrap_or_default())
}

/// The value `bytes` hold and nothing after it.
pub(super) fn decoded<T: DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    let (value, rest) = postcard::take_from_bytes(bytes).ok()?;
    rest.is_empty().then_some(value)
}

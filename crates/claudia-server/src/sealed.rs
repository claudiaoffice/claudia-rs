//! The bytes of everything sealed in a document's file and between its devices (D3196, D3274, D3275): who opened a replica, steps,
//! claims and releases, presence, people records and the keys of epochs. Each is one function that seals and one that opens, so that a
//! locked device, which has no keys, can use what checks signatures alone. Nothing uses them yet: that comes as the file is
//! encrypted (Taiga #1226).

mod document_keys;
mod entry;
mod epoch_keys;
mod opening;
mod people;
mod places;
mod reading;

use claudia_core::replication::{Dot, OpeningId};
use claudia_encrypt::OPENING_ID;

pub use document_keys::{DocumentKeys, KeptBytes, OwnKeys, ReadPeople};
pub use entry::{
    Entry, OpenedLock, OpenedStep, Stream, check_entry, hash_of, open_lock, open_step, read_entry, seal_lock, seal_step,
};
pub use epoch_keys::{EpochKeysLine, NewEpoch, hash_of_line};
pub use opening::{OpenedOpening, OpeningClear, OpeningRecord, check_opening, open_opening, seal_opening};
pub use people::{OpenedRecord, PeopleClear, SealedRecord, open_people_record, read_people_record, seal_people_record};
pub use places::{SealedPlace, SharedPlace, check_place, open_place, seal_place};

/// The version all of it is written in: the methods of D3192 and the layouts here.
const VERSION: u8 = 1;

/// A document as what is sealed for it names it: its creating step's opening and counter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentBytes([u8; OPENING_ID + 8]);

impl DocumentBytes {
    /// The document whose creating step is `document`.
    #[must_use]
    pub fn of(document: Dot) -> Self {
        let mut bytes = [0; OPENING_ID + 8];
        let (opening, counter) = bytes.split_at_mut(OPENING_ID);
        // An opening's id gets as many bytes as its key's hash gives (D3196) with the encrypted file; until then the rest are zeros.
        opening[..8].copy_from_slice(&document.opening.to_bytes());
        counter.copy_from_slice(&document.counter.to_be_bytes());
        Self(bytes)
    }
}

/// Where an object belongs: in which document and opening. It is signed and sealed with it, so that nobody can move it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// The document.
    pub document: DocumentBytes,
    /// The opening that made it, by the id made from its key.
    pub opening: [u8; OPENING_ID],
}

impl Place {
    fn bytes(&self) -> Vec<u8> {
        [&self.document.0[..], &self.opening].concat()
    }
}

/// The opening whose id is `id`, as the kernel names it: until its ids are as long, by the first half.
fn kernel_opening(id: [u8; OPENING_ID]) -> OpeningId {
    let mut first = [0; 8];
    first.copy_from_slice(&id[..8]);
    OpeningId::from_random(u64::from_be_bytes(first))
}

#[cfg(test)]
mod tests;

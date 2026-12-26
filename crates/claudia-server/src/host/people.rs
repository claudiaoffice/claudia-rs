//! A document's people records and key slots between devices (D3203): what an end has, by hash, and what it sends, as
//! bytes. Hashes never travel beside the bytes they name: whoever gets the bytes works them out.

use claudia_core::storage::{KeptPeople, KeySlotHash, PeopleRecordId, SealedKeySlot, SealedPeopleRecord};
use claudia_crypto::sha256;
use serde::{Deserialize, Serialize};

use super::PART_BYTES;

/// The most key slots a device keeps of one document. A slot more, which any device could send, is passed over: a
/// document has one for each user and each open invitation, so far fewer.
pub const KEY_SLOTS_LIMIT: usize = 1024;

/// Which people records and key slots an end of a connection has, and so is not to be sent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeopleHave {
    /// The people records.
    pub records: Vec<PeopleRecordId>,
    /// The key slots, and those dropped, which it does not want again.
    pub key_slots: Vec<KeySlotHash>,
}

impl PeopleHave {
    /// What a device that keeps `people` has.
    pub(super) fn of(people: &KeptPeople) -> Self {
        let here = people.key_slots.iter().map(|slot| slot.hash);
        Self {
            records: people.records.iter().map(|record| record.id).collect(),
            key_slots: here.chain(people.dropped_key_slots.iter().copied()).collect(),
        }
    }

    /// What of `people` this end lacks, in parts of at most [`PART_BYTES`], or one larger record alone: the records first,
    /// in the order they came.
    pub(super) fn lacks(&self, people: KeptPeople) -> Vec<PeopleBytes> {
        let mut parts = Parts::default();
        for record in people.records {
            if !self.records.contains(&record.id) {
                parts.part_for(record.bytes.len()).records.push(record.bytes);
            }
        }
        for slot in people.key_slots {
            if !self.key_slots.contains(&slot.hash) {
                parts.part_for(slot.bytes.len()).key_slots.push(slot.bytes);
            }
        }
        parts.parts
    }
}

/// People records and key slots for one frame each.
#[derive(Default)]
struct Parts {
    parts: Vec<PeopleBytes>,
    /// How many bytes the last one holds.
    bytes: usize,
}

impl Parts {
    /// The part that `bytes` more go into.
    fn part_for(&mut self, bytes: usize) -> &mut PeopleBytes {
        if self.parts.is_empty() || self.bytes + bytes > PART_BYTES {
            self.parts.push(PeopleBytes::default());
            self.bytes = 0;
        }
        self.bytes += bytes;
        let last = self.parts.len() - 1;
        &mut self.parts[last]
    }
}

/// People records and key slots as they travel between devices, each as its store keeps it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeopleBytes {
    /// The people records.
    pub records: Vec<Vec<u8>>,
    /// The key slots.
    pub key_slots: Vec<Vec<u8>>,
}

impl PeopleBytes {
    /// Whether there is nothing in it.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.records.is_empty() && self.key_slots.is_empty()
    }

    /// How many bytes its records and slots have.
    pub(super) fn size(&self) -> usize {
        self.records.iter().chain(&self.key_slots).map(Vec::len).sum()
    }

    /// The records and the slots, each named by the hash of its bytes.
    pub(super) fn named(self) -> (Vec<SealedPeopleRecord>, Vec<SealedKeySlot>) {
        let records = self.records.into_iter().map(|bytes| SealedPeopleRecord {
            id: PeopleRecordId(sha256(&bytes)),
            bytes,
        });
        let key_slots = self.key_slots.into_iter().map(|bytes| SealedKeySlot {
            hash: KeySlotHash(sha256(&bytes)),
            bytes,
        });
        (records.collect(), key_slots.collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(records: &[usize], key_slots: &[usize]) -> KeptPeople {
        let bytes = |sizes: &[usize]| (1..).zip(sizes).map(|(byte, &size)| vec![byte; size]).collect();
        let people = PeopleBytes {
            records: bytes(records),
            key_slots: bytes(key_slots),
        };
        let (records, key_slots) = people.named();
        KeptPeople {
            records,
            key_slots,
            ..KeptPeople::default()
        }
    }

    #[test]
    fn what_an_end_lacks_goes_in_parts_the_records_first() {
        let sizes = |parts: Vec<PeopleBytes>| -> Vec<(Vec<usize>, Vec<usize>)> {
            let sizes = |bytes: Vec<Vec<u8>>| bytes.iter().map(Vec::len).collect();
            parts
                .into_iter()
                .map(|part| (sizes(part.records), sizes(part.key_slots)))
                .collect()
        };
        let nothing = PeopleHave::default();
        assert_eq!(sizes(nothing.lacks(kept(&[], &[]))), []);
        assert_eq!(sizes(nothing.lacks(kept(&[7, 8], &[9]))), [(vec![7, 8], vec![9])]);
        let half = PART_BYTES / 2;
        assert_eq!(
            sizes(nothing.lacks(kept(&[half, half, 1, 2 * PART_BYTES], &[3, 4]))),
            [
                (vec![half, half], vec![]),
                (vec![1], vec![]),
                (vec![2 * PART_BYTES], vec![]),
                (vec![], vec![3, 4]),
            ]
        );
    }

    #[test]
    fn an_end_is_not_sent_what_it_has_nor_a_slot_it_dropped() {
        let people = kept(&[7, 8], &[9, 10]);
        assert_eq!(PeopleHave::of(&people).lacks(people.clone()), []);
        let dropped = KeptPeople {
            dropped_key_slots: [people.key_slots[0].hash].into(),
            ..KeptPeople::default()
        };
        let lacking = PeopleHave::of(&dropped).lacks(people.clone());
        assert_eq!(lacking.len(), 1);
        assert_eq!(lacking[0].records.len(), 2);
        assert_eq!(lacking[0].key_slots, [people.key_slots[1].bytes.clone()]);
    }

    #[test]
    fn people_bytes_know_their_size_and_whether_there_are_any() {
        assert!(PeopleBytes::default().is_empty());
        let record = PeopleBytes {
            records: vec![vec![1; 3]],
            ..PeopleBytes::default()
        };
        let slot = PeopleBytes {
            key_slots: vec![vec![1; 4]],
            ..record.clone()
        };
        assert!(!record.is_empty());
        assert!(
            !PeopleBytes {
                records: vec![],
                ..slot.clone()
            }
            .is_empty()
        );
        assert_eq!((record.size(), slot.size()), (3, 7));
    }
}

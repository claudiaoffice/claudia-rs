//! A document's people records and key slots between devices (D3203): what an end has, by hash, and what it sends, as
//! bytes. Hashes never travel beside the bytes they name: whoever gets the bytes works them out.

use std::collections::BTreeSet;

use claudia_core::replication::OpeningId;
use claudia_core::storage::{
    DroppedForGood, EpochKeysHash, KeptPeople, KeySlotHash, SEALED_LIMIT, SealedEpochKeys, SealedKeySlot,
    SealedPeopleRecord, SealedRecordHash,
};
use claudia_encrypt::sha256;
use serde::{Deserialize, Serialize};

use super::{PART_BYTES, StepRefusal};
use crate::sealed::hash_of_line;

/// The most key slots a device takes in of one document. A slot more that another device sends is passed over: a document
/// has one for each user and each open invitation, so far fewer. One made here is always kept.
pub const KEY_SLOTS_LIMIT: usize = 1024;

/// The most people records a device takes in of one document from others, but for those its users signed: a document has a few
/// for each user, so far fewer.
pub const PEOPLE_RECORDS_LIMIT: usize = 4096;

/// The most bytes of all people records together that a device takes in of one document from others, but for those its users signed: they are in memory while
/// somebody is signed in.
pub(super) const PEOPLE_RECORDS_BYTES: usize = 64 * 1024 * 1024;

/// The most bytes of one key slot: many times what version 1's have, which are all of one length.
const KEY_SLOT_LIMIT: usize = 4096;

/// Which people records and key slots an end of a connection has, and so is not to be sent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeopleHave {
    /// The lines with epochs' keys.
    pub epoch_keys: Vec<EpochKeysHash>,
    /// The people records, and those dropped for good.
    pub records: Vec<SealedRecordHash>,
    /// The key slots, and those dropped, which it does not want again.
    pub key_slots: Vec<KeySlotHash>,
    /// The openings it dropped for good: it wants nothing they made (D3360).
    pub dropped_openings: Vec<OpeningId>,
}

impl PeopleHave {
    /// What a device that keeps `people` and dropped `dropped` for good has.
    pub(super) fn of(people: &KeptPeople, dropped: &[DroppedForGood]) -> Self {
        let mut records: Vec<_> = people.records.iter().map(|record| record.hash).collect();
        let mut dropped_openings = Vec::new();
        for &what in dropped {
            match what {
                DroppedForGood::Opening(opening) => dropped_openings.push(opening),
                DroppedForGood::PeopleRecord(hash) => records.push(hash),
            }
        }
        let here = people.key_slots.iter().map(|slot| slot.hash);
        Self {
            epoch_keys: people.epoch_keys.iter().map(|line| line.hash).collect(),
            records,
            key_slots: here.chain(people.dropped_key_slots.keys().copied()).collect(),
            dropped_openings,
        }
    }

    /// What of `people` this end lacks, in parts of at most [`PART_BYTES`], or one larger record alone: the lines with keys
    /// first, then the records, in the order they came.
    pub(super) fn lacks(&self, people: KeptPeople) -> Vec<PeopleBytes> {
        // Both ends can have thousands.
        let lines_there: BTreeSet<_> = self.epoch_keys.iter().collect();
        let records_there: BTreeSet<_> = self.records.iter().collect();
        let slots_there: BTreeSet<_> = self.key_slots.iter().collect();
        let epoch_keys = people.epoch_keys.into_iter();
        let records = people.records.into_iter();
        let key_slots = people.key_slots.into_iter();
        let lacking = PeopleBytes {
            epoch_keys: epoch_keys
                .filter(|line| !lines_there.contains(&line.hash))
                .map(|line| line.bytes)
                .collect(),
            records: records
                .filter(|record| !records_there.contains(&record.hash))
                .map(|record| record.bytes)
                .collect(),
            key_slots: key_slots
                .filter(|slot| !slots_there.contains(&slot.hash))
                .map(|slot| slot.bytes)
                .collect(),
        };
        lacking.in_parts()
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
    /// The lines with epochs' keys, which go first: the records name them.
    pub epoch_keys: Vec<Vec<u8>>,
    /// The people records.
    pub records: Vec<Vec<u8>>,
    /// The key slots.
    pub key_slots: Vec<Vec<u8>>,
}

impl PeopleBytes {
    /// Refuses a record or a slot larger than a device takes, with all that came beside it.
    pub(super) fn check_limits(&self) -> Result<(), StepRefusal> {
        let within = |bytes: &[Vec<u8>], limit| bytes.iter().all(|bytes| bytes.len() <= limit);
        if within(&self.epoch_keys, SEALED_LIMIT)
            && within(&self.records, SEALED_LIMIT)
            && within(&self.key_slots, KEY_SLOT_LIMIT)
        {
            return Ok(());
        }
        tracing::warn!("a people record or key slot over the limit is refused");
        Err(StepRefusal::Limit)
    }

    /// The same in parts for one frame each, of at most [`PART_BYTES`], or one larger record alone: the lines with keys first, then the records, in
    /// their order. None when there is nothing.
    pub(super) fn in_parts(self) -> Vec<Self> {
        let mut parts = Parts::default();
        for line in self.epoch_keys {
            parts.part_for(line.len()).epoch_keys.push(line);
        }
        for record in self.records {
            parts.part_for(record.len()).records.push(record);
        }
        for slot in self.key_slots {
            parts.part_for(slot.len()).key_slots.push(slot);
        }
        parts.parts
    }

    /// How many bytes its lines, records and slots have.
    pub(super) fn size(&self) -> usize {
        self.epoch_keys
            .iter()
            .chain(&self.records)
            .chain(&self.key_slots)
            .map(Vec::len)
            .sum()
    }

    /// The lines, the records and the slots, each named by the hash of its bytes.
    pub(crate) fn named(self) -> (Vec<SealedEpochKeys>, Vec<SealedPeopleRecord>, Vec<SealedKeySlot>) {
        let epoch_keys = self.epoch_keys.into_iter().map(|bytes| SealedEpochKeys {
            hash: hash_of_line(&bytes),
            bytes,
        });
        let records = self.records.into_iter().map(|bytes| SealedPeopleRecord {
            hash: SealedRecordHash(sha256(&bytes)),
            bytes,
        });
        let key_slots = self.key_slots.into_iter().map(|bytes| SealedKeySlot {
            hash: KeySlotHash(sha256(&bytes)),
            bytes,
        });
        (epoch_keys.collect(), records.collect(), key_slots.collect())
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
            ..PeopleBytes::default()
        };
        let (_, records, key_slots) = people.named();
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
        assert_eq!(PeopleHave::of(&people, &[]).lacks(people.clone()), []);
        let dropped = KeptPeople {
            dropped_key_slots: [(people.key_slots[0].hash, None)].into(),
            ..KeptPeople::default()
        };
        let lacking = PeopleHave::of(&dropped, &[]).lacks(people.clone());
        assert_eq!(lacking.len(), 1);
        assert_eq!(lacking[0].records.len(), 2);
        assert_eq!(lacking[0].key_slots, [people.key_slots[1].bytes.clone()]);
    }

    #[test]
    fn people_bytes_know_their_size() {
        let people = PeopleBytes {
            epoch_keys: vec![vec![1; 2]],
            records: vec![vec![1; 3]],
            key_slots: vec![vec![1; 4]],
        };
        assert_eq!(people.size(), 9);
    }
}

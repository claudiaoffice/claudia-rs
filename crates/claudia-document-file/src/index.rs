//! Where each line of a document's file is, and what it holds, as the store learns it at opening and with each write
//! (D3087): only ids, offsets and lengths stay in memory; steps and blobs are read from the disk when asked for.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::{BufRead, Read};
use std::path::Path;

use claudia_core::replication::{Dot, OpeningId};
use claudia_core::storage::{
    BlobAddress, DROPPED_LIMIT, DroppedForGood, EpochKeysHash, KeySlotHash, SealedRecordHash, SpentCode, TakeBack,
};

use crate::record::{self, Record};
use crate::{Error, io_error};

/// Where a line is in the file: its first byte and its length, its line feed included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Place {
    /// How far into the file the line starts.
    pub(crate) offset: u64,
    /// How many bytes it has.
    pub(crate) length: u64,
}

/// The lines of a file that are live, by what they hold.
#[derive(Debug)]
pub(crate) struct Index {
    /// The document, as the first line names it.
    pub(crate) document: Dot,
    /// The line of each opening's record.
    pub(crate) openings: BTreeMap<OpeningId, Place>,
    /// Each step's id and line, in the order appended.
    pub(crate) steps: Vec<(Dot, Place)>,
    /// The number of each step in `steps`.
    pub(crate) numbers: BTreeMap<Dot, usize>,
    /// Each lock entry not pruned, its id and line, in the order appended.
    pub(crate) locks: Vec<(Dot, Place)>,
    /// The line of the last prune, which holds the floor.
    pub(crate) floor: Option<Place>,
    /// Each blob's line, by its address.
    pub(crate) blobs: BTreeMap<BlobAddress, Place>,
    /// The line of the cover.
    pub(crate) cover: Option<Place>,
    /// The hash and line of each line with an epoch's keys, in the order appended.
    pub(crate) epoch_keys: Vec<(EpochKeysHash, Place)>,
    /// Each people record's hash and line, in the order appended.
    pub(crate) people: Vec<(SealedRecordHash, Place)>,
    /// Each key slot's line, by its hash.
    pub(crate) key_slots: BTreeMap<KeySlotHash, Place>,
    /// The key slots dropped, which are never kept again (D3203), and the codes that opened them.
    pub(crate) dropped_key_slots: BTreeMap<KeySlotHash, Option<SpentCode>>,
    /// The lines that say so.
    pub(crate) drops: Vec<Place>,
    /// What was dropped for good last, the oldest first, each with the line that says so (D3360).
    pub(crate) dropped: VecDeque<(DroppedForGood, Place)>,
    /// Whether the line of a dropped key slot is still in the file: it is compacted at the next opening, whatever its
    /// size, as an old password or a used code opens that slot (D3203).
    pub(crate) holds_a_dropped_key_slot: bool,
    /// How many bytes of the file are dead: pruned lock entries, prunes a later one replaced, and what was taken back. A dropped key slot needs
    /// no counting, as one is enough to compact the file.
    pub(crate) dead: u64,
}

impl Index {
    /// That of a file of `document` with only its first line.
    pub(crate) fn of(document: Dot) -> Self {
        Self {
            document,
            openings: BTreeMap::new(),
            steps: Vec::new(),
            numbers: BTreeMap::new(),
            locks: Vec::new(),
            floor: None,
            blobs: BTreeMap::new(),
            cover: None,
            epoch_keys: Vec::new(),
            people: Vec::new(),
            key_slots: BTreeMap::new(),
            dropped_key_slots: BTreeMap::new(),
            drops: Vec::new(),
            dropped: VecDeque::new(),
            holds_a_dropped_key_slot: false,
            dead: 0,
        }
    }

    /// As [`refuses`](Self::refuses), for a line found in a file: two steps or records under one id are no reason, as somebody may have changed the
    /// one's, and who reads what stands on them tells which is right (D3274).
    fn refuses_as_found(&self, record: &Record) -> Option<&'static str> {
        match record {
            Record::Step(_) | Record::Opening(_) => None,
            other => self.refuses(other),
        }
    }

    /// Why `record` cannot follow the lines taken in so far, if it cannot: a step or a blob kept twice.
    pub(crate) fn refuses(&self, record: &Record) -> Option<&'static str> {
        match record {
            Record::Step(step) if self.numbers.contains_key(&step.id) => Some("a step is kept twice"),
            Record::Opening(record) if self.openings.contains_key(&record.id) => Some("an opening is kept twice"),
            Record::Blob { address, .. } if self.blobs.contains_key(address) => Some("a blob is kept twice"),
            Record::Opening(record) if self.is_dropped(DroppedForGood::Opening(record.id)) => {
                Some("an opening is kept after it was dropped")
            }
            Record::EpochKeys(keys) if self.epoch_keys.iter().any(|(hash, _)| *hash == keys.hash) => {
                Some("an epoch's keys are kept twice")
            }
            Record::People(record) if self.people.iter().any(|(hash, _)| *hash == record.hash) => {
                Some("a people record is kept twice")
            }
            Record::People(record) if self.is_dropped(DroppedForGood::PeopleRecord(record.hash)) => {
                Some("a people record is kept after it was dropped")
            }
            Record::KeySlot(slot) if self.key_slots.contains_key(&slot.hash) => Some("a key slot is kept twice"),
            Record::KeySlot(slot) if self.dropped_key_slots.contains_key(&slot.hash) => {
                Some("a key slot is kept after it was dropped")
            }
            Record::Step(_)
            | Record::Opening(_)
            | Record::TakeBack(_)
            | Record::Blob { .. }
            | Record::Cover(_)
            | Record::EpochKeys(_)
            | Record::Forget(_)
            | Record::People(_)
            | Record::KeySlot(_)
            | Record::Lock(_)
            | Record::Prune { .. }
            | Record::DropKeySlots(_)
            | Record::Drop(_) => None,
        }
    }

    /// Takes in `record`, the line at `place`, which [`Index::refuses`] did not refuse.
    pub(crate) fn add(&mut self, record: &Record, place: Place) {
        match record {
            Record::Step(step) => {
                self.numbers.entry(step.id).or_insert(self.steps.len());
                self.steps.push((step.id, place));
            }
            Record::Lock(entry) => self.locks.push((entry.id, place)),
            Record::Opening(record) => {
                self.openings.entry(record.id).or_insert(place);
            }
            Record::TakeBack(back) => self.take_back(back, place),
            Record::Prune { ids, .. } => {
                let ids: BTreeSet<&Dot> = ids.iter().collect();
                let dead = &mut self.dead;
                self.locks.retain(|(id, line)| {
                    let pruned = ids.contains(id);
                    if pruned {
                        *dead += line.length;
                    }
                    !pruned
                });
                if let Some(replaced) = self.floor.replace(place) {
                    self.dead += replaced.length;
                }
            }
            Record::Blob { address, .. } => {
                self.blobs.insert(*address, place);
            }
            Record::Cover(_) => {
                if let Some(replaced) = self.cover.replace(place) {
                    self.dead += replaced.length;
                }
            }
            Record::EpochKeys(keys) => self.epoch_keys.push((keys.hash, place)),
            Record::Forget(forgotten) => {
                // The line itself is dead with what it names: it is about lines before it only.
                let mut dead = place.length;
                let mut stays = |line: &Place, stays: bool| {
                    dead += if stays { 0 } else { line.length };
                    stays
                };
                self.epoch_keys
                    .retain(|(hash, line)| stays(line, !forgotten.epoch_keys.contains(hash)));
                self.people
                    .retain(|(hash, line)| stays(line, !forgotten.records.contains(hash)));
                self.key_slots
                    .retain(|hash, line| stays(line, !forgotten.key_slots.contains(hash)));
                self.dead += dead;
            }
            Record::People(record) => self.people.push((record.hash, place)),
            Record::KeySlot(slot) => {
                self.key_slots.insert(slot.hash, place);
            }
            Record::DropKeySlots(slots) => {
                for slot in slots {
                    if self.key_slots.remove(&slot.hash).is_some() {
                        self.holds_a_dropped_key_slot = true;
                    }
                    self.dropped_key_slots.entry(slot.hash).or_insert(slot.code);
                }
                self.drops.push(place);
            }
            Record::Drop(dropped) => self.drop_for_good(dropped, place),
        }
    }

    /// Whether `what` was dropped for good, as far as is remembered.
    pub(crate) fn is_dropped(&self, what: DroppedForGood) -> bool {
        self.dropped.iter().any(|(dropped, _)| *dropped == what)
    }

    /// Forgets what `dropped`, the line at `place`, names, and remembers that, but for what was dropped longest ago.
    fn drop_for_good(&mut self, dropped: &[DroppedForGood], place: Place) {
        let (mut openings, mut records) = (BTreeSet::new(), BTreeSet::new());
        for &what in dropped {
            match what {
                DroppedForGood::Opening(opening) => drop(openings.insert(opening)),
                DroppedForGood::PeopleRecord(hash) => drop(records.insert(hash)),
            }
            self.dropped.push_back((what, place));
        }
        // Most of what is dropped was never here: then the steps, which can be many, are not gone through. What an opening made comes after its record, but where
        // nothing is signed.
        let no_records = self.openings.is_empty();
        let made_here = self.steps.iter().chain(&self.locks).map(|(id, _)| id.opening);
        let made_here: BTreeSet<OpeningId> = made_here.filter(|_| no_records).collect();
        openings.retain(|id| self.openings.contains_key(id) || made_here.contains(id));
        let mut dead = 0;
        let mut stays = |line: &Place, stays: bool| {
            dead += if stays { 0 } else { line.length };
            stays
        };
        self.people.retain(|(hash, line)| stays(line, !records.contains(hash)));
        if !openings.is_empty() {
            self.openings.retain(|id, line| stays(line, !openings.contains(id)));
            self.steps
                .retain(|(id, line)| stays(line, !openings.contains(&id.opening)));
            self.locks
                .retain(|(id, line)| stays(line, !openings.contains(&id.opening)));
        }
        self.dead += dead;
        if !openings.is_empty() {
            self.number_the_steps();
        }
        // Whole lines are forgotten: a file read again, or compacted, then says the same as before.
        while self.dropped.len() > DROPPED_LIMIT
            && let Some(&(_, oldest)) = self.dropped.front()
            && oldest != place
        {
            self.dropped.retain(|(_, line)| *line != oldest);
            self.dead += oldest.length;
        }
    }

    /// Says anew which number each step has, once some are gone.
    fn number_the_steps(&mut self) {
        self.numbers.clear();
        for (number, (id, _)) in self.steps.iter().enumerate() {
            self.numbers.entry(*id).or_insert(number);
        }
    }

    /// Forgets what `back`, the line at `place`, names. That line is dead with it: it is about lines before it only.
    fn take_back(&mut self, back: &TakeBack, place: Place) {
        let mut dead = place.length;
        let mut stays = |line: &Place, stays: bool| {
            dead += if stays { 0 } else { line.length };
            stays
        };
        self.openings.retain(|&id, line| stays(line, !back.names_record(id)));
        let (mut step_stays, mut lock_stays) = (back.stays_of_steps(), back.stays_of_locks());
        self.steps.retain(|(id, line)| stays(line, step_stays(*id)));
        self.locks.retain(|(id, line)| stays(line, lock_stays(*id)));
        self.dead += dead;
        self.number_the_steps();
    }

    /// Every live line, in the order of the file.
    pub(crate) fn live(&self) -> Vec<Place> {
        let mut live: Vec<Place> = self.steps.iter().chain(&self.locks).map(|&(_, place)| place).collect();
        live.extend(self.openings.values());
        live.extend(self.floor);
        live.extend(self.blobs.values());
        live.extend(self.cover);
        live.extend(self.epoch_keys.iter().map(|&(_, place)| place));
        live.extend(self.people.iter().map(|&(_, place)| place));
        live.extend(self.key_slots.values());
        live.extend(&self.drops);
        live.extend(self.dropped.iter().map(|&(_, place)| place));
        live.sort_unstable();
        // One line can name several things dropped.
        live.dedup();
        live
    }
}

/// What opening learnt from a file.
#[derive(Debug)]
pub(crate) struct Scanned {
    /// Its live lines.
    pub(crate) index: Index,
    /// How long it is up to the end of its last good line: what comes after is a torn tail.
    pub(crate) length: u64,
    /// How long it is, a torn tail included.
    pub(crate) end: u64,
}

/// The document in the file at `path`, read from `reader` no further than the first line of a step: `None` when it
/// has none yet, as when a crash cut its first line or its first step's short.
pub(crate) fn document_in(mut reader: impl BufRead, path: &Path) -> Result<Option<Dot>, Error> {
    let mut line = Vec::new();
    // Not to the first line feed: a file of another kind may have none for as long as it is.
    let read = (&mut reader)
        .take(LONGEST_HEADER)
        .read_until(b'\n', &mut line)
        .map_err(io_error(path))?;
    if read == 0 || !line.ends_with(b"\n") && record::begins_a_header(&line) {
        return Ok(None);
    }
    let document = record::check_header(&line, path)?;
    let mut number = 1;
    loop {
        line.clear();
        number += 1;
        if reader.read_until(b'\n', &mut line).map_err(io_error(path))? == 0 {
            return Ok(None);
        }
        match record::parse(&line) {
            Some(Record::Step(_)) => return Ok(Some(document)),
            Some(_) => {}
            None if reader.fill_buf().map_err(io_error(path))?.is_empty() => return Ok(None),
            None => {
                return Err(Error::Damaged {
                    path: path.to_owned(),
                    line: number,
                });
            }
        }
    }
}

/// How much of a file is read to find its first line: a newer format's may be longer than this one's.
const LONGEST_HEADER: u64 = 4096;

/// Reads the file at `path` from `reader` once, from its first line, which must be `header`.
pub(crate) fn scan(mut reader: impl BufRead, path: &Path) -> Result<Scanned, Error> {
    let mut line = Vec::new();
    let read = |reader: &mut dyn BufRead, line: &mut Vec<u8>| {
        line.clear();
        reader.read_until(b'\n', line).map_err(io_error(path))
    };
    read(&mut reader, &mut line)?;
    let document = record::check_header(&line, path)?;
    let mut scanned = Scanned {
        index: Index::of(document),
        length: line.len() as u64,
        end: line.len() as u64,
    };
    let mut offset = scanned.length;
    let mut number = 1;
    // The number of the line that is not a record, if any: a torn tail, unless any line follows it.
    let mut first_bad = None;
    loop {
        let length = read(&mut reader, &mut line)? as u64;
        if length == 0 {
            return Ok(scanned);
        }
        number += 1;
        // A crash tears one line at the most, as each line was on the disk before the next was written.
        if let Some(line) = first_bad {
            return Err(Error::Damaged {
                path: path.to_owned(),
                line,
            });
        }
        match record::parse(&line) {
            Some(record) => {
                if let Some(reason) = scanned.index.refuses_as_found(&record) {
                    return Err(Error::Corrupt {
                        path: path.to_owned(),
                        reason,
                    });
                }
                scanned.index.add(&record, Place { offset, length });
                scanned.length = offset + length;
            }
            None => first_bad = Some(number),
        }
        offset += length;
        scanned.end = offset;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Were it not counted, junk dropped again and again would make the file longer for good.
    #[test]
    fn a_line_that_drops_is_dead_once_all_it_dropped_is_forgotten() {
        let opening = |number: usize| OpeningId::from_random(number as u128 + 1);
        let mut index = Index::of(Dot {
            opening: opening(0),
            counter: 1,
        });
        let mut dead = Vec::new();
        for line in 0..4 {
            let of_line = line * DROPPED_LIMIT / 2..(line + 1) * DROPPED_LIMIT / 2;
            let dropped = of_line.map(|number| DroppedForGood::Opening(opening(number)));
            let place = Place {
                offset: 1000 * line as u64,
                length: 1000 + line as u64,
            };
            index.add(&Record::Drop(dropped.collect()), place);
            dead.push(index.dead);
        }
        assert_eq!(dead, [0, 0, 1000, 2001]);
    }
}

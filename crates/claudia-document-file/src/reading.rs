//! Reading a document's file that nobody works on, without a trace (D3229): its store is never opened, which would tidy it.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use claudia_core::replication::Dot;
use claudia_core::storage::{CoverLine, MemoryStore, Store};

use crate::index::{self, Place};
use crate::record::{self, Record};
use crate::{Error, durable, io_error};

/// The steps, the lock stream, the people records and the key slots in the document's file at `file`, read whole and
/// checked as
/// [`JsonLinesStore::open`](crate::JsonLinesStore::open) checks them, but without its blobs. Nothing is written, neither
/// the file nor beside it, also when it ends in a torn line or is worth compacting; a store may have it open.
///
/// # Errors
///
/// When the file cannot be read, is of a newer format, is not a document's file, or is damaged.
pub fn read(file: &Path) -> Result<MemoryStore, Error> {
    let opened = File::open(file).map_err(io_error(file))?;
    let index = index::scan(BufReader::new(&opened), file)?.index;
    let record_at = |place: Place| {
        let line = durable::read_at(&opened, place.offset, place.length).map_err(io_error(file))?;
        record::parse(&line).ok_or_else(|| Error::Corrupt {
            path: file.to_owned(),
            reason: "a line changed while the file was read",
        })
    };
    let mut store = MemoryStore::default();
    let kept = index.steps.iter().chain(&index.locks).map(|&(_, place)| place);
    let mut openings: Vec<Place> = index.openings.values().copied().collect();
    openings.sort_unstable();
    let people = index.epoch_keys.iter().map(|&(_, place)| place);
    let people = people.chain(index.people.iter().map(|&(_, place)| place));
    let mut dropped: Vec<Place> = index.dropped.iter().map(|&(_, place)| place).collect();
    dropped.dedup();
    let people = people.chain(index.key_slots.into_values()).chain(index.drops);
    let people = people.chain(dropped).chain(index.cover);
    for place in openings.into_iter().chain(kept).chain(index.floor).chain(people) {
        // A store in memory refuses nothing.
        let Ok(()) = match record_at(place)? {
            Record::Step(step) => store.append(step),
            Record::Lock(entry) => store.append_lock(entry),
            Record::Prune { floor, .. } => store.prune_locks(&[], &floor),
            Record::Opening(record) => store.add_opening(record),
            // No line that lives.
            Record::TakeBack(_) | Record::Blob { .. } | Record::ForgetEpochKeys(_) => Ok(()),
            Record::Cover(cover) => store.set_cover(&cover),
            Record::EpochKeys(keys) => store.add_epoch_keys(keys).map(drop),
            Record::People(record) => store.add_people_record(record).map(drop),
            Record::KeySlot(slot) => store.add_key_slot(slot).map(drop),
            Record::DropKeySlots(slots) => store.drop_key_slots(&slots),
            Record::Drop(dropped) => store.drop_for_good(&dropped),
        };
    }
    Ok(store)
}

/// What a document's file says without being read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileCover {
    /// The document, by its creating step.
    pub document: Dot,
    /// Its cover, if there is one.
    pub cover: Option<CoverLine>,
    /// How many steps the file has.
    pub steps: usize,
}

/// The document that the file at `file` says it holds, and its cover, without opening its store: every line is checked, and none kept in memory.
///
/// # Errors
///
/// As [`read`].
pub fn cover_in(file: &Path) -> Result<FileCover, Error> {
    let opened = File::open(file).map_err(io_error(file))?;
    let index = index::scan(BufReader::new(&opened), file)?.index;
    let said = |cover| FileCover {
        document: index.document,
        cover,
        steps: index.steps.len(),
    };
    let Some(place) = index.cover else {
        return Ok(said(None));
    };
    let line = durable::read_at(&opened, place.offset, place.length).map_err(io_error(file))?;
    match record::parse(&line) {
        Some(Record::Cover(cover)) => Ok(said(Some(cover))),
        _ => Err(Error::Corrupt {
            path: file.to_owned(),
            reason: "a line changed while the file was read",
        }),
    }
}

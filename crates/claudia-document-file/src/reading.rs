//! Reading a document's file that nobody works on, without a trace (D3229): its store is never opened, which would tidy it.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use claudia_core::storage::{MemoryStore, Store};

use crate::index::{self, Place};
use crate::record::{self, Record};
use crate::{Error, durable, io_error};

/// The steps and the lock stream in the document's file at `file`, read whole and checked as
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
    for place in kept.chain(index.floor) {
        // A store in memory refuses nothing.
        let Ok(()) = match record_at(place)? {
            Record::Step(step) => store.append(step),
            Record::Lock(entry) => store.append_lock(entry),
            Record::Prune { floor, .. } => store.prune_locks(&[], &floor),
            Record::Blob { .. } => Ok(()),
        };
    }
    Ok(store)
}

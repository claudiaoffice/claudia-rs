//! The store of one file of JSON Lines (D3087), its saved session in a file beside it (D3088).

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use claudia_core::replication::{AuthorId, Dot, OpeningId, VersionVector};
use claudia_core::storage::{
    BlobAddress, CoverLine, DroppedForGood, DroppedKeySlot, KeptPeople, SealedEpochKeys, SealedKeySlot, SealedLock,
    SealedOpening, SealedPeopleRecord, SealedStep, Store, TakeBack, ToForget,
};

use crate::guard::Guard;
use crate::index::{self, Index, Place};
use crate::record::{self, Record};
use crate::{Error, compact, durable, io_error, session};

/// A document's store in one file of JSON Lines, unencrypted: its first line names the format, and each other line
/// holds a step, a lock claim or release, a prune of the lock stream with its floor, a blob, a people record or a key
/// slot, checked by a CRC (D3087, D3203). The saved session is a file beside it (D3088). Each write is on the disk before
/// the store returns. Only ids and where their lines are stay in memory. One store per file in this program; other programs are kept out by the
/// working folder's lock (D3222).
#[derive(Debug)]
pub struct JsonLinesStore {
    path: PathBuf,
    /// Where the saved session is kept before anyone signed in; that of an author has their id after it (D3188).
    sessions: PathBuf,
    /// Where the saved session in use is.
    session: PathBuf,
    file: File,
    /// That this store has the file open: no other store in this program opens it until this one is dropped.
    guard: Guard,
    index: Index,
    /// How long the file is that the store vouches for: every line in it is whole and on the disk. What comes after,
    /// up to `end`, is a torn tail or what a failed write left, and is cut off before the next write.
    length: u64,
    /// How long the store left the file, or found it at opening. A file of another length was changed by somebody else,
    /// and is not written to (D3223).
    end: u64,
    /// The end of the last line the store vouches for, at most [`KNOWN_ENDING`] bytes, by which it knows its file.
    ending: Vec<u8>,
    /// A flush failed: the store writes nothing more, as a flush retried may report success without the data. The line
    /// may still be in the system's cache, which a new store would read and write after: it is opened again only after
    /// the program restarts.
    failed: bool,
    /// A write was refused, as somebody else changed the file (D3223): kept, as the file may be put back a moment later.
    changed: bool,
}

/// How a document's file stands to what its store wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileState {
    /// It is as the store left it, or found it.
    AsItWas,
    /// Somebody else changed, moved or deleted it, or it cannot be looked at: the store wrote nothing since. It may be
    /// opened again.
    Changed,
    /// A flush failed: it must not be opened again before the program restarts.
    Failed,
}

/// What is at a path, seen from the store of a document's file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileAt {
    /// The store's own file, as the store left it.
    Own,
    /// Another file, or the store's own after somebody else wrote in it.
    Other,
    /// Nothing.
    Missing,
}

/// How many bytes of the last line the store compares before it writes: more than the line's CRC, which tells one line
/// from another.
const KNOWN_ENDING: u64 = 64;

impl JsonLinesStore {
    /// Makes the file of the document `document`, by its creating step, at `file`, with its first line and no step, for [`JsonLinesStore::open`] to open; its
    /// folder must exist. A crash can leave the first line cut short, which [`document_in`](crate::document_in) reads as a
    /// file with no step.
    ///
    /// # Errors
    ///
    /// When something has the name already, which is left as it is: an [`Error::Io`] of the kind `AlreadyExists`; and
    /// when the file cannot be written, which then may be left with no whole line.
    pub fn make(file: &Path, document: Dot) -> Result<(), Error> {
        durable::write_new(file, record::header(document).as_bytes())
    }

    /// The store in the file at `file`, which [`JsonLinesStore::make`] made, its saved session at `session`. Reads every line once; passes over a torn last line, which only a crash leaves; deletes temporary
    /// files a crash left; and compacts the file when its dead lines pass 1 MiB and a quarter of it, or hold a dropped key
    /// slot.
    ///
    /// # Errors
    ///
    /// When the file is missing, which is never made here, so that a document whose file is gone does not come back empty
    /// (D3223); when another store in this program has it open; when it cannot be read; when it is of a newer or an
    /// older format, which is then left as it is; when its first line is not this store's; when a line is damaged or a
    /// blob, people record or key slot kept twice, which is refused, never repaired; and when the folder cannot
    /// be flushed after a compaction.
    pub fn open(file: impl Into<PathBuf>, session: impl Into<PathBuf>) -> Result<Self, Error> {
        let path = file.into();
        let guard = Guard::take(&path)?;
        let store = Self::open_as_it_is(path, session.into(), guard)?;
        if compact::is_worth_it(&store.index, store.length) && compact::compact(&store.path, &store.file, &store.index)?
        {
            return Self::open_as_it_is(store.path, store.sessions, store.guard);
        }
        Ok(store)
    }

    /// Opens the store as [`JsonLinesStore::open`] does, in a file that exists, without compacting it.
    fn open_as_it_is(path: PathBuf, session: PathBuf, guard: Guard) -> Result<Self, Error> {
        // Not opened for appending: Windows lets a handle that only appends neither cut the file nor flush it.
        let file = File::options()
            .read(true)
            .write(true)
            .open(&path)
            .map_err(io_error(&path))?;
        let scanned = index::scan(BufReader::new(&file), &path)?;
        // Only now: a file this version refuses, such as one of a newer format, is left as it is with its own.
        // Beside the file itself, where a link leads to one.
        durable::remove_temporary(&std::fs::canonicalize(&path).map_err(io_error(&path))?)?;
        durable::remove_temporary(&session)?;
        let known = scanned.length.min(KNOWN_ENDING);
        let ending = durable::read_at(&file, scanned.length - known, known).map_err(io_error(&path))?;
        Ok(Self {
            path,
            sessions: session.clone(),
            session,
            file,
            guard,
            index: scanned.index,
            length: scanned.length,
            end: scanned.end,
            ending,
            failed: false,
            changed: false,
        })
    }

    /// The document the file says it holds.
    #[must_use]
    pub fn document(&self) -> Dot {
        self.index.document
    }

    /// How the file stands to what this store wrote, looked at now.
    #[must_use]
    pub fn file_state(&self) -> FileState {
        if self.failed {
            FileState::Failed
        } else if self.changed || self.check_unchanged().is_err() {
            FileState::Changed
        } else {
            FileState::AsItWas
        }
    }

    /// What is at `path`, where this store's file may be: under its own name, or renamed.
    ///
    /// # Errors
    ///
    /// When it cannot be looked at.
    pub fn file_at(&self, path: &Path) -> Result<FileAt, Error> {
        match durable::leads_to(path, &self.file).map_err(io_error(path))? {
            None => return Ok(FileAt::Missing),
            Some(false) => return Ok(FileAt::Other),
            Some(true) => {}
        }
        if self.file.metadata().map_err(io_error(path))?.len() != self.end {
            return Ok(FileAt::Other);
        }
        let known = self.ending.len() as u64;
        let ending = durable::read_at(&self.file, self.length - known, known).map_err(io_error(path))?;
        Ok(if ending == self.ending {
            FileAt::Own
        } else {
            FileAt::Other
        })
    }

    /// Writes `record` as the next line, and takes it in.
    fn write(&mut self, record: &Record) -> Result<(), Error> {
        // What else is here already is passed over before.
        if let Some(reason) = self.index.refuses(record) {
            return Err(Error::Refused {
                path: self.path.clone(),
                reason,
            });
        }
        if self.failed {
            return Err(Error::Failed {
                path: self.path.clone(),
            });
        }
        self.check_unchanged().inspect_err(|_| self.changed = true)?;
        if self.end > self.length {
            self.file.set_len(self.length).map_err(io_error(&self.path))?;
            self.end = self.length;
        }
        let line = record::line(record);
        durable::write_at(&self.file, &line, self.length).map_err(|error| self.write_failed(error))?;
        self.file.sync_data().map_err(|error| self.flush_failed(error))?;
        let place = Place {
            offset: self.length,
            length: line.len() as u64,
        };
        self.length += place.length;
        self.end = self.length;
        self.ending = line[line
            .len()
            .saturating_sub(usize::try_from(KNOWN_ENDING).unwrap_or(usize::MAX))..]
            .to_vec();
        self.index.add(record, place);
        Ok(())
    }

    /// Checks that the file is as this store left it, as a person or another program can reach it (D3223): still the one
    /// its path leads to, as long, and with the same last line. It leaves a moment before the write in which the file
    /// can still change.
    ///
    /// # Errors
    ///
    /// [`Error::Changed`] when it is not; nothing is written, and nothing cut off.
    fn check_unchanged(&self) -> Result<(), Error> {
        match self.file_at(&self.path)? {
            FileAt::Own => Ok(()),
            FileAt::Other | FileAt::Missing => Err(Error::Changed {
                path: self.path.clone(),
            }),
        }
    }

    /// Keeps how long a write that failed with `error` left the file, as a full disk does, so that what it left is cut
    /// off before the next one.
    fn write_failed(&mut self, error: std::io::Error) -> Error {
        if let Ok(left) = self.file.metadata() {
            self.end = left.len();
        }
        io_error(&self.path)(error)
    }

    /// Refuses every write from now on, after a flush failed with `error`, and cuts off the line it left, if the system
    /// lets it: in the cache alone, the line could be lost to a power cut while lines after it were not.
    fn flush_failed(&mut self, error: std::io::Error) -> Error {
        self.failed = true;
        let _ = self.file.set_len(self.length);
        io_error(&self.path)(error)
    }

    /// What `wanted` takes from the record on the line at `place`, which must be one it takes.
    fn read<T>(&self, place: Place, wanted: impl FnOnce(Record) -> Option<T>) -> Result<T, Error> {
        let line = durable::read_at(&self.file, place.offset, place.length).map_err(io_error(&self.path))?;
        record::parse(&line)
            .and_then(wanted)
            .ok_or_else(|| self.corrupt("a line changed since the store was opened"))
    }

    fn corrupt(&self, reason: &'static str) -> Error {
        Error::Corrupt {
            path: self.path.clone(),
            reason,
        }
    }

    fn read_step(&self, place: Place) -> Result<SealedStep, Error> {
        self.read(place, |record| match record {
            Record::Step(step) => Some(step),
            _ => None,
        })
    }

    /// The record of an opening whose line is at `place`.
    fn read_opening(&self, place: Place) -> Result<SealedOpening, Error> {
        self.read(place, |record| match record {
            Record::Opening(record) => Some(record),
            _ => None,
        })
    }

    /// The lock entry whose line is at `place`.
    fn read_lock(&self, place: Place) -> Result<SealedLock, Error> {
        self.read(place, |record| match record {
            Record::Lock(entry) => Some(entry),
            _ => None,
        })
    }
}

impl Store for JsonLinesStore {
    type Error = Error;

    fn append(&mut self, step: SealedStep) -> Result<(), Error> {
        self.write(&Record::Step(step))
    }

    fn step(&self, id: Dot) -> Result<Option<SealedStep>, Error> {
        self.index
            .numbers
            .get(&id)
            .map(|&number| self.read_step(self.index.steps[number].1))
            .transpose()
    }

    fn missing_from(&self, version_vector: &VersionVector) -> Result<Vec<SealedStep>, Error> {
        self.index
            .steps
            .iter()
            .filter(|(id, _)| !version_vector.contains(*id))
            .map(|&(_, place)| self.read_step(place))
            .collect()
    }

    fn add_opening(&mut self, record: SealedOpening) -> Result<(), Error> {
        self.write(&Record::Opening(record))
    }

    fn opening(&self, opening: OpeningId) -> Result<Option<SealedOpening>, Error> {
        let place = self.index.openings.get(&opening);
        place.map(|&place| self.read_opening(place)).transpose()
    }

    fn openings(&self) -> Result<Vec<SealedOpening>, Error> {
        let mut places: Vec<Place> = self.index.openings.values().copied().collect();
        places.sort_unstable();
        places.into_iter().map(|place| self.read_opening(place)).collect()
    }

    /// One line says it, so that all of it goes or nothing.
    fn take_back(&mut self, back: &TakeBack) -> Result<(), Error> {
        self.write(&Record::TakeBack(*back))
    }

    /// A blob at an address already here is passed over: it is on the disk already.
    fn put_blob(&mut self, address: BlobAddress, bytes: &[u8]) -> Result<(), Error> {
        if self.index.blobs.contains_key(&address) {
            return Ok(());
        }
        self.write(&Record::Blob {
            address,
            bytes: bytes.to_vec(),
        })
    }

    fn blob(&self, address: &BlobAddress) -> Result<Option<Vec<u8>>, Error> {
        let Some(&place) = self.index.blobs.get(address) else {
            return Ok(None);
        };
        self.read(place, |record| match record {
            Record::Blob { bytes, .. } => Some(Some(bytes)),
            _ => None,
        })
    }

    fn append_lock(&mut self, entry: SealedLock) -> Result<(), Error> {
        self.write(&Record::Lock(entry))
    }

    fn locks(&self) -> Result<Vec<SealedLock>, Error> {
        self.index
            .locks
            .iter()
            .map(|&(_, place)| self.read_lock(place))
            .collect()
    }

    fn lock(&self, id: Dot) -> Result<Option<SealedLock>, Error> {
        let kept = self.index.locks.iter().rev().find(|(kept, _)| *kept == id);
        kept.map(|&(_, place)| self.read_lock(place)).transpose()
    }

    /// One line names the entries pruned, of those here, and holds the floor: it is written whole or not at all.
    fn prune_locks(&mut self, pruned: &[Dot], floor: &[u8]) -> Result<(), Error> {
        let kept: std::collections::BTreeSet<Dot> = self.index.locks.iter().map(|&(id, _)| id).collect();
        let ids = pruned.iter().copied().filter(|id| kept.contains(id)).collect();
        self.write(&Record::Prune {
            ids,
            floor: floor.to_vec(),
        })
    }

    fn lock_floor(&self) -> Result<Option<Vec<u8>>, Error> {
        let Some(place) = self.index.floor else {
            return Ok(None);
        };
        self.read(place, |record| match record {
            Record::Prune { floor, .. } => Some(Some(floor)),
            _ => None,
        })
    }

    fn add_epoch_keys(&mut self, keys: SealedEpochKeys) -> Result<bool, Error> {
        if self.index.epoch_keys.iter().any(|(hash, _)| *hash == keys.hash) {
            return Ok(false);
        }
        self.write(&Record::EpochKeys(keys)).map(|()| true)
    }

    /// One line names all of it that is here; none is written when nothing is.
    fn forget_people(&mut self, forgotten: &ToForget) -> Result<(), Error> {
        let index = &self.index;
        let here = ToForget {
            epoch_keys: those(&forgotten.epoch_keys, |hash| {
                index.epoch_keys.iter().any(|(here, _)| here == hash)
            }),
            records: those(&forgotten.records, |hash| {
                index.people.iter().any(|(here, _)| here == hash)
            }),
            key_slots: those(&forgotten.key_slots, |hash| index.key_slots.contains_key(hash)),
        };
        if here.is_empty() {
            return Ok(());
        }
        self.write(&Record::Forget(here))
    }

    fn add_people_record(&mut self, record: SealedPeopleRecord) -> Result<bool, Error> {
        let is_here = self.index.people.iter().any(|(hash, _)| *hash == record.hash);
        if is_here || self.index.is_dropped(DroppedForGood::PeopleRecord(record.hash)) {
            return Ok(false);
        }
        self.write(&Record::People(record)).map(|()| true)
    }

    fn add_key_slot(&mut self, slot: SealedKeySlot) -> Result<bool, Error> {
        if self.index.key_slots.contains_key(&slot.hash) || self.index.dropped_key_slots.contains_key(&slot.hash) {
            return Ok(false);
        }
        self.write(&Record::KeySlot(slot)).map(|()| true)
    }

    /// One line names them all: they are dropped together or not at all. Nothing is written when each was dropped
    /// before.
    fn drop_key_slots(&mut self, dropped: &[DroppedKeySlot]) -> Result<(), Error> {
        let before = &self.index.dropped_key_slots;
        let is_new = |slot: &&DroppedKeySlot| !before.contains_key(&slot.hash);
        let slots: Vec<DroppedKeySlot> = dropped.iter().filter(is_new).copied().collect();
        if slots.is_empty() {
            return Ok(());
        }
        self.write(&Record::DropKeySlots(slots))
    }

    /// One line names them all, as with key slots.
    fn drop_for_good(&mut self, dropped: &[DroppedForGood]) -> Result<(), Error> {
        let is_new = |what: &DroppedForGood| !self.index.is_dropped(*what);
        let mut seen = std::collections::BTreeSet::new();
        let dropped: Vec<DroppedForGood> = dropped
            .iter()
            .copied()
            .filter(is_new)
            .filter(|what| seen.insert(*what))
            .collect();
        if dropped.is_empty() {
            return Ok(());
        }
        self.write(&Record::Drop(dropped))
    }

    fn dropped(&self) -> Result<Vec<DroppedForGood>, Error> {
        Ok(self.index.dropped.iter().map(|&(what, _)| what).collect())
    }

    /// A cover that says the same writes nothing.
    fn set_cover(&mut self, cover: &CoverLine) -> Result<(), Error> {
        if self.cover()?.as_ref() == Some(cover) {
            return Ok(());
        }
        self.write(&Record::Cover(cover.clone()))
    }

    fn cover(&self) -> Result<Option<CoverLine>, Error> {
        let Some(place) = self.index.cover else {
            return Ok(None);
        };
        self.read(place, |record| match record {
            Record::Cover(cover) => Some(Some(cover)),
            _ => None,
        })
    }

    fn people(&self) -> Result<KeptPeople, Error> {
        let epoch_keys = self.index.epoch_keys.iter().map(|&(_, place)| {
            self.read(place, |record| match record {
                Record::EpochKeys(keys) => Some(keys),
                _ => None,
            })
        });
        let records = self.index.people.iter().map(|&(_, place)| {
            self.read(place, |record| match record {
                Record::People(record) => Some(record),
                _ => None,
            })
        });
        let key_slots = self.index.key_slots.values().map(|&place| {
            self.read(place, |record| match record {
                Record::KeySlot(slot) => Some(slot),
                _ => None,
            })
        });
        Ok(KeptPeople {
            epoch_keys: epoch_keys.collect::<Result<_, _>>()?,
            records: records.collect::<Result<_, _>>()?,
            key_slots: key_slots.collect::<Result<_, _>>()?,
            dropped_key_slots: self.index.dropped_key_slots.clone(),
        })
    }

    fn use_session_of(&mut self, author: AuthorId) -> Result<(), Error> {
        let session = session::path_of(&self.sessions, author);
        durable::remove_temporary(&session)?;
        self.session = session;
        Ok(())
    }

    fn save_session(&mut self, sealed: &[u8]) -> Result<(), Error> {
        session::write(&self.session, sealed)
    }

    fn session(&self) -> Result<Option<Vec<u8>>, Error> {
        session::read(&self.session)
    }

    fn clear_session(&mut self) -> Result<(), Error> {
        session::remove(&self.session)
    }
}

/// Those of `hashes` that are here.
fn those<T: Copy>(hashes: &[T], is_here: impl Fn(&T) -> bool) -> Vec<T> {
    hashes.iter().filter(|hash| is_here(hash)).copied().collect()
}

#[cfg(test)]
mod tests;

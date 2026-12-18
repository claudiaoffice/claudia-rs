//! The store of one file of JSON Lines (D3087), its saved session in a file beside it (D3088).

use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;

use claudia_core::replication::{Dot, VersionVector};
use claudia_core::storage::{BlobAddress, SealedLock, SealedStep, Store};

use crate::guard::Guard;
use crate::index::{self, Index, Place};
use crate::record::{self, Record};
use crate::{Error, compact, durable, io_error, session};

/// A document's store in one file of JSON Lines, unencrypted: its first line names the format, and each other line
/// holds a step, a lock claim or release, a prune of the lock stream with its floor, or a blob, checked by a CRC
/// (D3087). The saved session is a file beside it (D3088). Each write is on the disk before the store returns. Only
/// ids and where their lines are stay in memory. One store per file in this program; other programs are kept out by the
/// data folder's lock (D3084).
#[derive(Debug)]
pub struct JsonLinesStore {
    path: PathBuf,
    session: PathBuf,
    file: File,
    /// That this store has the file open: no other store in this program opens it until this one is dropped.
    guard: Guard,
    index: Index,
    /// How long the file is that the store vouches for: every line in it is whole and on the disk. What comes after,
    /// a torn tail or what a failed write left, is cut off before the next write.
    length: u64,
    /// A flush failed: the store writes nothing more, as a flush retried may report success without the data. The line
    /// may still be in the system's cache, which a new store would read and write after: it is opened again only after
    /// the program restarts.
    failed: bool,
}

impl JsonLinesStore {
    /// The store in the file at `file`, made with its first line if it does not exist, its saved session at
    /// `session`. Reads every line once; passes over a torn last line, which only a crash leaves; deletes temporary
    /// files a crash left; and compacts the file when its dead lines pass 1 MiB and a quarter of it.
    ///
    /// # Errors
    ///
    /// When another store in this program has the file open; when the file cannot be read or made; when it is of a newer format,
    /// which is then left as it is; when its first line is not this store's; when a line is damaged or a step or blob
    /// kept twice, which is refused, never repaired; and when the folder cannot be flushed after a compaction.
    pub fn open(file: impl Into<PathBuf>, session: impl Into<PathBuf>) -> Result<Self, Error> {
        let path = file.into();
        durable::make_parent(&path)?;
        if !path.try_exists().map_err(io_error(&path))? {
            durable::write(&path, record::header(record::DOCUMENT).as_bytes())?;
        }
        let guard = Guard::take(&path)?;
        let store = Self::open_as_it_is(path, session.into(), guard)?;
        if compact::is_worth_it(&store.index, store.length) && compact::compact(&store.path, &store.file, &store.index)?
        {
            return Self::open_as_it_is(store.path, store.session, store.guard);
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
        durable::remove_temporary(&path)?;
        durable::remove_temporary(&session)?;
        Ok(Self {
            path,
            session,
            file,
            guard,
            index: scanned.index,
            length: scanned.length,
            failed: false,
        })
    }

    /// Writes `record` as the next line, and takes it in.
    fn write(&mut self, record: &Record) -> Result<(), Error> {
        // A blob here already is passed over before: only a step comes here twice.
        if self.index.refuses(record).is_some() {
            return Err(Error::Refused {
                path: self.path.clone(),
                reason: "a step is stored already",
            });
        }
        if self.failed {
            return Err(Error::Failed {
                path: self.path.clone(),
            });
        }
        let on_disk = self.file.metadata().map_err(io_error(&self.path))?.len();
        if on_disk < self.length {
            return Err(self.corrupt("the file is shorter than the store wrote it"));
        }
        if on_disk > self.length {
            self.file.set_len(self.length).map_err(io_error(&self.path))?;
        }
        let line = record::line(record);
        durable::write_at(&self.file, &line, self.length).map_err(io_error(&self.path))?;
        self.file.sync_data().map_err(|error| self.flush_failed(error))?;
        let place = Place {
            offset: self.length,
            length: line.len() as u64,
        };
        self.length += place.length;
        self.index.add(record, place);
        Ok(())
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
            .map(|&(_, place)| {
                self.read(place, |record| match record {
                    Record::Lock(entry) => Some(entry),
                    _ => None,
                })
            })
            .collect()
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

#[cfg(test)]
mod tests {
    use claudia_core::replication::OpeningId;

    use super::*;

    /// A failed flush cannot be caused without a file system that fails on purpose; what follows it can.
    #[test]
    fn a_failed_flush_cuts_off_its_line_and_refuses_every_write_after_it() {
        let folder = std::env::temp_dir().join(format!("claudia-document-file-failed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut store = JsonLinesStore::open(folder.join("document.jsonl"), folder.join("session")).unwrap();
        let before = std::fs::read(folder.join("document.jsonl")).unwrap();
        let step = SealedStep {
            id: Dot {
                opening: OpeningId::from_random(1),
                counter: 1,
            },
            bytes: vec![1],
        };
        let line = record::line(&Record::Step(step.clone()));
        durable::write_at(&store.file, &line, store.length).unwrap();
        let error = store.flush_failed(std::io::Error::other("the disk failed"));
        assert!(error.to_string().ends_with("the disk failed"));
        assert_eq!(std::fs::read(folder.join("document.jsonl")).unwrap(), before);
        let error = store.append(step).unwrap_err();
        assert!(matches!(&error, Error::Failed { .. }));
        assert!(
            error
                .to_string()
                .ends_with("the store writes nothing more until the program restarts")
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

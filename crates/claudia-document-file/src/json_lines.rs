//! The store of one file of JSON Lines (D3087), its saved session in a file beside it (D3088).

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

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
/// working folder's lock (D3222).
#[derive(Debug)]
pub struct JsonLinesStore {
    path: PathBuf,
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
    /// Makes a document's file at `file`, with its first line and no step, for [`JsonLinesStore::open`] to open; its
    /// folder must exist. A crash can leave the first line cut short, which [`first_step`](crate::first_step) reads as a
    /// file with no step.
    ///
    /// # Errors
    ///
    /// When something has the name already, which is left as it is: an [`Error::Io`] of the kind `AlreadyExists`; and
    /// when the file cannot be written, which then may be left with no whole line.
    pub fn make(file: &Path) -> Result<(), Error> {
        durable::write_new(file, record::header(record::DOCUMENT).as_bytes())
    }

    /// The store in the file at `file`, which [`JsonLinesStore::make`] made, its saved session at `session`. Reads every line once; passes over a torn last line, which only a crash leaves; deletes temporary
    /// files a crash left; and compacts the file when its dead lines pass 1 MiB and a quarter of it.
    ///
    /// # Errors
    ///
    /// When the file is missing, which is never made here, so that a document whose file is gone does not come back empty
    /// (D3223); when another store in this program has it open; when it cannot be read; when it is of a newer format,
    /// which is then left as it is; when its first line is not this store's; when a line is damaged or a step or blob
    /// kept twice, which is refused, never repaired; and when the folder cannot be flushed after a compaction.
    pub fn open(file: impl Into<PathBuf>, session: impl Into<PathBuf>) -> Result<Self, Error> {
        let path = file.into();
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
        // Beside the file itself, where a link leads to one.
        durable::remove_temporary(&std::fs::canonicalize(&path).map_err(io_error(&path))?)?;
        durable::remove_temporary(&session)?;
        let known = scanned.length.min(KNOWN_ENDING);
        let ending = durable::read_at(&file, scanned.length - known, known).map_err(io_error(&path))?;
        Ok(Self {
            path,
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

    /// A new store in a folder of the test's own, which the test deletes.
    fn new_store(test: &str) -> (PathBuf, JsonLinesStore) {
        let folder = std::env::temp_dir().join(format!("claudia-document-file-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("document.jsonl");
        JsonLinesStore::make(&file).unwrap();
        let store = JsonLinesStore::open(file, folder.join("session")).unwrap();
        (folder, store)
    }

    fn step() -> SealedStep {
        SealedStep {
            id: Dot {
                opening: OpeningId::from_random(1),
                counter: 1,
            },
            bytes: vec![1],
        }
    }

    /// A write that failed part way, as a full disk leaves it, is cut off by the next write. It cannot be caused without
    /// a file system that fails on purpose; what follows it can.
    #[test]
    fn what_a_failed_write_left_is_cut_off_before_the_next_write() {
        let (folder, mut store) = new_store("failed-write");
        let line = record::line(&Record::Step(step()));
        let whole = [std::fs::read(folder.join("document.jsonl")).unwrap(), line.clone()].concat();
        durable::write_at(
            &store.file,
            b"{\"t\":\"step\",\"id\":{\"o\":\"00000000000000",
            store.length,
        )
        .unwrap();
        let error = store.write_failed(std::io::Error::other("the disk is full"));
        assert!(error.to_string().ends_with("the disk is full"));
        store.append(step()).unwrap();
        assert_eq!(std::fs::read(folder.join("document.jsonl")).unwrap(), whole);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// Must not break: E18.13. A file that somebody replaced may be opened again, as nothing was written to it; after a
    /// failed flush never, whatever else happened to the file.
    #[test]
    fn must_not_break_a_failed_flush_is_told_from_a_file_somebody_changed() {
        let (folder, mut store) = new_store("file-state");
        let file = folder.join("document.jsonl");
        assert_eq!(store.file_state(), FileState::AsItWas);
        store.append(step()).unwrap();
        assert_eq!(store.file_state(), FileState::AsItWas, "its own write is no change");
        let whole = std::fs::read(&file).unwrap();
        std::fs::write(&file, [&whole[..], b"more\n"].concat()).unwrap();
        assert_eq!(store.file_state(), FileState::Changed);
        let mut next = step();
        next.id.counter = 2;
        assert!(matches!(store.append(next), Err(Error::Changed { .. })));
        std::fs::write(&file, &whole).unwrap();
        assert_eq!(store.file_state(), FileState::Changed, "a write was refused meanwhile");
        store.flush_failed(std::io::Error::other("the disk failed"));
        assert_eq!(store.file_state(), FileState::Failed);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// Must not break: E18.13. The store knows its own file under another name, and never takes another for it, though it
    /// looks the same.
    #[test]
    fn must_not_break_the_store_knows_its_own_file_from_another_one() {
        let (folder, store) = new_store("file-at");
        let (file, moved) = (folder.join("document.jsonl"), folder.join("moved"));
        let whole = std::fs::read(&file).unwrap();
        assert_eq!(store.file_at(&file).unwrap(), FileAt::Own);
        std::fs::rename(&file, &moved).unwrap();
        assert_eq!(store.file_at(&file).unwrap(), FileAt::Missing);
        assert_eq!(store.file_at(&moved).unwrap(), FileAt::Own);
        std::fs::write(&file, &whole).unwrap();
        assert_eq!(store.file_at(&file).unwrap(), FileAt::Other, "a copy");
        std::fs::write(&moved, [&whole[..], b"more\n"].concat()).unwrap();
        assert_eq!(store.file_at(&moved).unwrap(), FileAt::Other, "longer");
        std::fs::write(&moved, vec![b'x'; whole.len()]).unwrap();
        assert_eq!(
            store.file_at(&moved).unwrap(),
            FileAt::Other,
            "as long, with another end"
        );
        drop(store);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_file_ends_whole_only_after_a_line_break() {
        let (folder, store) = new_store("ends-whole");
        let file = folder.join("document.jsonl");
        assert!(crate::ends_whole(&file).unwrap());
        drop(store);
        for cut_short in ["", "{\"claudia\":2,"] {
            std::fs::write(&file, cut_short).unwrap();
            assert!(!crate::ends_whole(&file).unwrap(), "{cut_short:?}");
        }
        std::fs::remove_file(&file).unwrap();
        assert!(crate::ends_whole(&file).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// A line that is another record than the store remembers there, as somebody changed the file, is never taken for the one
    /// asked for; nor is a line the file no longer reaches.
    #[test]
    fn a_line_that_is_not_what_the_store_remembers_is_an_error() {
        let (folder, mut store) = new_store("another-record");
        let entry = SealedLock {
            id: step().id,
            bytes: vec![2],
        };
        let address = BlobAddress([1; 32]);
        store.append(step()).unwrap();
        store.append_lock(entry.clone()).unwrap();
        store.put_blob(address, b"picture").unwrap();
        store.prune_locks(&[], b"floor").unwrap();
        assert_eq!(store.step(step().id).unwrap(), Some(step()));
        assert_eq!(store.locks().unwrap(), [entry]);
        assert_eq!(store.blob(&address).unwrap().unwrap(), b"picture");
        assert_eq!(store.lock_floor().unwrap().unwrap(), b"floor");

        let (of_the_step, of_the_lock) = (store.index.steps[0].1, store.index.locks[0].1);
        store.index.steps[0].1 = of_the_lock;
        assert!(matches!(store.step(step().id), Err(Error::Corrupt { .. })));
        store.index.steps[0].1 = of_the_step;
        store.index.blobs.insert(address, of_the_step);
        store.index.floor = Some(of_the_step);
        store.index.locks[0].1 = of_the_step;
        assert!(matches!(store.blob(&address), Err(Error::Corrupt { .. })));
        assert!(matches!(store.lock_floor(), Err(Error::Corrupt { .. })));
        assert!(matches!(store.locks(), Err(Error::Corrupt { .. })));
        store.file.set_len(of_the_step.offset + 1).unwrap();
        assert!(matches!(store.step(step().id), Err(Error::Io { .. })));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// A failed flush cannot be caused without a file system that fails on purpose; what follows it can.
    #[test]
    fn a_failed_flush_cuts_off_its_line_and_refuses_every_write_after_it() {
        let (folder, mut store) = new_store("failed-flush");
        let before = std::fs::read(folder.join("document.jsonl")).unwrap();
        let step = step();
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

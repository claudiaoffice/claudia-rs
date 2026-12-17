//! Where a document is kept on disk (D3053). For now this is the store of development, [`PlainFileStore`]: plain,
//! unencrypted files in a folder, one per step, per lock entry and per blob. M9 brings the encrypted document file
//! beside it, behind the same trait, [`Store`] (D3035).
//!
//! Every file is written atomically (a temporary file, flushed, renamed into place) and carries its format version;
//! a file cut short is found when the store is opened, and a file of a newer format is refused and left as it is.
//! One writer per document (coding standards §14): two processes appending to one folder would take the same
//! numbers.

mod base64;
mod compact;
mod crc;
mod durable;
mod frame;
mod index;
mod json_lines;
mod locking;
mod record;
mod session;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use claudia_core::replication::{Dot, VersionVector};
use claudia_core::storage::{BlobAddress, SealedLock, SealedStep, Store};

pub use frame::FILE_FORMAT;
use frame::Kind;
pub use json_lines::JsonLinesStore;
pub use record::FORMAT;

/// A document's store in a folder, unencrypted, for development: `steps/` holds the sealed steps, one file each,
/// numbered in the order they were appended from 1 with twenty digits; `blobs/` holds the blobs, one file each,
/// named by their address in hexadecimal; `locks/` holds the lock claims and releases as `steps/` holds steps, with
/// the gaps that pruning leaves, and `lock-floor` how far the pruned ones went; `session` holds the device's saved lock
/// session. Steps and lock entries are read from disk when asked for; only their ids stay in memory.
#[derive(Debug)]
pub struct PlainFileStore {
    folder: PathBuf,
    /// The id of each lock entry, by its number.
    locks: BTreeMap<usize, Dot>,
    /// The id of each step, in the order appended: the step numbered `n` is at `n - 1`.
    order: Vec<Dot>,
    /// The number of each step.
    numbers: BTreeMap<Dot, usize>,
}

impl PlainFileStore {
    /// The store in `folder`, made empty if it does not exist. Reads every step file once, to check that it is whole
    /// and to learn its id; leaves temporary files of a crash out, and deletes them once every step file was read.
    ///
    /// # Errors
    ///
    /// When the folder cannot be read or made, a step file is cut short, of a newer format, or not a step file of
    /// this store, or a number is missing among the steps.
    pub fn open(folder: impl Into<PathBuf>) -> Result<Self, Error> {
        let folder = folder.into();
        durable::make_folders(&folder, &[STEPS, BLOBS, locking::LOCKS])?;
        let mut store = Self {
            folder,
            locks: BTreeMap::new(),
            order: Vec::new(),
            numbers: BTreeMap::new(),
        };
        let (numbers, mut temporaries) = store.numbered_files(STEPS)?;
        if numbers.iter().enumerate().any(|(index, &number)| number != index + 1) {
            return Err(Error::Corrupt {
                path: store.folder.join(STEPS),
                reason: "a step is missing among the numbered steps",
            });
        }
        for number in numbers {
            let id = store.read_step(number)?.id;
            store.numbers.insert(id, number);
            store.order.push(id);
        }
        let (numbers, more) = store.numbered_files(locking::LOCKS)?;
        temporaries.extend(more);
        for number in numbers {
            let id = store.read_lock(number)?.id;
            store.locks.insert(number, id);
        }
        // Only now: a store this version refuses, such as one of a newer format, is left as it is.
        for path in temporaries {
            std::fs::remove_file(&path).map_err(io_error(&path))?;
        }
        Ok(store)
    }

    /// The numbers of the files in the folder `part`, in order, and the temporary files a crash left there.
    fn numbered_files(&self, part: &str) -> Result<(Vec<usize>, Vec<PathBuf>), Error> {
        let folder = self.folder.join(part);
        let mut numbers = Vec::new();
        let mut temporaries = Vec::new();
        for entry in std::fs::read_dir(&folder).map_err(io_error(&folder))? {
            let path = entry.map_err(io_error(&folder))?.path();
            if path.extension().is_some_and(|ending| ending == durable::TEMPORARY) {
                temporaries.push(path);
                continue;
            }
            let number = path
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.parse::<usize>().ok())
                .ok_or_else(|| Error::Corrupt {
                    path: path.clone(),
                    reason: "it is not a step file of this store",
                })?;
            numbers.push(number);
        }
        numbers.sort_unstable();
        Ok((numbers, temporaries))
    }

    fn step_path(&self, number: usize) -> PathBuf {
        self.folder.join(STEPS).join(format!("{number:020}"))
    }

    fn blob_path(&self, address: &BlobAddress) -> PathBuf {
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        let name: String = address
            .0
            .iter()
            .flat_map(|byte| [DIGITS[usize::from(byte >> 4)], DIGITS[usize::from(byte & 0xf)]])
            .map(char::from)
            .collect();
        self.folder.join(BLOBS).join(name)
    }

    /// The step numbered `number`.
    fn read_step(&self, number: usize) -> Result<SealedStep, Error> {
        let path = self.step_path(number);
        let file = std::fs::read(&path).map_err(|source| Error::Io {
            path: path.clone(),
            source,
        })?;
        let (id, bytes) = locking::split_body(frame::unframe(Kind::Step, &file, &path)?, &path)?;
        Ok(SealedStep { id, bytes })
    }
}

impl Store for PlainFileStore {
    type Error = Error;

    /// Writes the step as the next numbered file. When writing fails, the number stays free, and the next append
    /// writes over whatever the failure left.
    fn append(&mut self, step: SealedStep) -> Result<(), Error> {
        let body = locking::body(step.id, &step.bytes);
        durable::write(&self.step_path(self.order.len() + 1), &frame::frame(Kind::Step, &body))?;
        self.order.push(step.id);
        self.numbers.insert(step.id, self.order.len());
        Ok(())
    }

    fn step(&self, id: Dot) -> Result<Option<SealedStep>, Error> {
        self.numbers.get(&id).map(|&number| self.read_step(number)).transpose()
    }

    fn missing_from(&self, version_vector: &VersionVector) -> Result<Vec<SealedStep>, Error> {
        (1..=self.order.len())
            .filter(|&number| !version_vector.contains(self.order[number - 1]))
            .map(|number| self.read_step(number))
            .collect()
    }

    fn put_blob(&mut self, address: BlobAddress, bytes: &[u8]) -> Result<(), Error> {
        let path = self.blob_path(&address);
        if path.exists() {
            // It may be one that an earlier put renamed into place but failed to flush the folder of: flush it now, so
            // that success always means durable.
            let folder = self.folder.join(BLOBS);
            return durable::sync_folder(&folder).map_err(io_error(&folder));
        }
        durable::write(&path, &frame::frame(Kind::Blob, bytes))
    }

    fn blob(&self, address: &BlobAddress) -> Result<Option<Vec<u8>>, Error> {
        let path = self.blob_path(address);
        let file = match std::fs::read(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(source) => return Err(Error::Io { path, source }),
        };
        Ok(Some(frame::unframe(Kind::Blob, &file, &path)?.to_vec()))
    }

    /// Writes the entry as the next numbered file, as a step is written.
    fn append_lock(&mut self, entry: SealedLock) -> Result<(), Error> {
        self.write_lock(&entry)
    }

    fn locks(&self) -> Result<Vec<SealedLock>, Error> {
        self.locks.keys().map(|&number| self.read_lock(number)).collect()
    }

    /// Writes the floor first, then deletes the entries' files.
    fn prune_locks(&mut self, pruned: &[Dot], floor: &[u8]) -> Result<(), Error> {
        self.prune(pruned, floor)
    }

    fn lock_floor(&self) -> Result<Option<Vec<u8>>, Error> {
        self.read_floor()
    }

    fn save_session(&mut self, sealed: &[u8]) -> Result<(), Error> {
        self.write_session(sealed)
    }

    fn session(&self) -> Result<Option<Vec<u8>>, Error> {
        self.read_session()
    }

    fn clear_session(&mut self) -> Result<(), Error> {
        self.remove_session()
    }
}

/// How to turn a failure of the file system at `path` into an [`Error`].
pub(crate) fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> Error + use<> {
    let path = path.to_owned();
    move |source| Error::Io { path, source }
}

/// The folder of the steps.
const STEPS: &str = "steps";
/// The folder of the blobs.
const BLOBS: &str = "blobs";

/// Why the store failed. Each names the file or folder.
#[derive(Debug)]
pub enum Error {
    /// The file system failed.
    Io {
        /// The file or folder.
        path: PathBuf,
        /// What the system said.
        source: std::io::Error,
    },
    /// The file is shorter or longer than it says: cut short, or added to, by something other than this store, which
    /// never leaves a file half written.
    Torn {
        /// The file.
        path: PathBuf,
    },
    /// The file was written in a newer format than this version reads. It is left as it is.
    NewerFormat {
        /// The file.
        path: PathBuf,
        /// The format it names.
        found: u16,
    },
    /// A line of the document's file is damaged: it is not a whole record with its CRC right, and a good line comes
    /// after it, so it is no torn tail a crash left. The file is refused, never repaired.
    Damaged {
        /// The file.
        path: PathBuf,
        /// The line's number, from 1 for the first line.
        line: usize,
    },
    /// A flush failed earlier: the store writes nothing more until it is opened again.
    Failed {
        /// The file.
        path: PathBuf,
    },
    /// The file or folder is not what this store writes.
    Corrupt {
        /// The file or folder.
        path: PathBuf,
        /// What is wrong.
        reason: &'static str,
    },
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
            Self::Torn { path } => write!(formatter, "{}: the file is not as long as it says", path.display()),
            Self::NewerFormat { path, found } => write!(
                formatter,
                "{}: the file is in format {found}, newer than format {FILE_FORMAT} that this version reads",
                path.display()
            ),
            Self::Damaged { path, line } => write!(formatter, "{}: line {line} is damaged", path.display()),
            Self::Failed { path } => write!(
                formatter,
                "{}: a flush failed, so the store writes nothing more until it is opened again",
                path.display()
            ),
            Self::Corrupt { path, reason } => write!(formatter, "{}: {reason}", path.display()),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Torn { .. }
            | Self::NewerFormat { .. }
            | Self::Damaged { .. }
            | Self::Failed { .. }
            | Self::Corrupt { .. } => None,
        }
    }
}

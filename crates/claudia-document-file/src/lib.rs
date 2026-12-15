//! Where a document is kept on disk (D3053). For now this is the store of development, [`PlainFileStore`]: plain,
//! unencrypted files in a folder, one per step and one per blob. M9 brings the encrypted document file beside it,
//! behind the same trait, [`Store`] (D3035).
//!
//! Every file is written atomically (a temporary file, flushed, renamed into place) and carries its format version;
//! a file cut short is found when the store is opened, and a file of a newer format is refused and left as it is.
//! One writer per document (coding standards §14): two processes appending to one folder would take the same
//! numbers.

mod durable;
mod frame;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use claudia_core::replication::{DeviceId, Dot, VersionVector};
use claudia_core::storage::{BlobAddress, SealedStep, Store};

pub use frame::FILE_FORMAT;
use frame::Kind;

/// A document's store in a folder, unencrypted, for development: `steps/` holds the sealed steps, one file each,
/// numbered in the order they were appended from 1 with twenty digits; `blobs/` holds the blobs, one file each,
/// named by their address in hexadecimal. Steps are read from disk when asked for; only their ids stay in memory.
#[derive(Debug)]
pub struct PlainFileStore {
    folder: PathBuf,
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
        durable::make_folders(&folder, &[STEPS, BLOBS])?;
        let mut store = Self {
            folder,
            order: Vec::new(),
            numbers: BTreeMap::new(),
        };
        let (numbers, temporaries) = store.step_files()?;
        for number in numbers {
            let id = store.read_step(number)?.id;
            store.numbers.insert(id, number);
            store.order.push(id);
        }
        // Only now: a store this version refuses, such as one of a newer format, is left as it is.
        for path in temporaries {
            std::fs::remove_file(&path).map_err(io_error(&path))?;
        }
        Ok(store)
    }

    /// The numbers of the step files, checked to run from 1 without a gap, and the temporary files a crash left.
    fn step_files(&self) -> Result<(Vec<usize>, Vec<PathBuf>), Error> {
        let folder = self.folder.join(STEPS);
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
        if numbers.iter().enumerate().any(|(index, &number)| number != index + 1) {
            return Err(Error::Corrupt {
                path: folder,
                reason: "a step is missing among the numbered steps",
            });
        }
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
        let body = frame::unframe(Kind::Step, &file, &path)?;
        let Some((device, rest)) = body.split_first_chunk::<8>() else {
            return Err(Error::Corrupt {
                path,
                reason: "it names no step",
            });
        };
        let Some((counter, bytes)) = rest.split_first_chunk::<8>() else {
            return Err(Error::Corrupt {
                path,
                reason: "it names no step",
            });
        };
        let id = Dot {
            device: DeviceId::from_random(u64::from_be_bytes(*device)),
            counter: u64::from_be_bytes(*counter),
        };
        Ok(SealedStep {
            id,
            bytes: bytes.to_vec(),
        })
    }
}

impl Store for PlainFileStore {
    type Error = Error;

    /// Writes the step as the next numbered file. When writing fails, the number stays free, and the next append
    /// writes over whatever the failure left.
    fn append(&mut self, step: SealedStep) -> Result<(), Error> {
        let mut body = Vec::with_capacity(16 + step.bytes.len());
        body.extend_from_slice(&step.id.device.to_bytes());
        body.extend_from_slice(&step.id.counter.to_be_bytes());
        body.extend_from_slice(&step.bytes);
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
}

/// How to turn a failure of the file system at `path` into an [`Error`].
fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> Error + use<> {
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
            Self::Corrupt { path, reason } => write!(formatter, "{}: {reason}", path.display()),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Torn { .. } | Self::NewerFormat { .. } | Self::Corrupt { .. } => None,
        }
    }
}

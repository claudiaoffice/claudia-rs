//! The lock stream and the saved session in the plain-file store (D3032, D3028): `locks/` holds the claims and
//! releases, one file each, numbered in the order appended (a prune leaves gaps); `lock-floor` holds how far the pruned
//! ones went, and `session` the device's saved lock session.

use std::path::{Path, PathBuf};

use claudia_core::replication::{Dot, OpeningId};
use claudia_core::storage::SealedLock;

use crate::frame::{self, Kind};
use crate::{Error, PlainFileStore, durable, io_error};

/// The folder of the lock entries.
pub(crate) const LOCKS: &str = "locks";
/// The file of the lock stream's floor.
const FLOOR: &str = "lock-floor";
/// The file of the saved session.
const SESSION: &str = "session";

impl PlainFileStore {
    pub(crate) fn lock_path(&self, number: usize) -> PathBuf {
        self.folder.join(LOCKS).join(format!("{number:020}"))
    }

    /// Writes `entry` as the lock file numbered after the last.
    pub(crate) fn write_lock(&mut self, entry: &SealedLock) -> Result<(), Error> {
        let number = self.locks.last_key_value().map_or(1, |(&number, _)| number + 1);
        durable::write(
            &self.lock_path(number),
            &frame::frame(Kind::Lock, &body(entry.id, &entry.bytes)),
        )?;
        self.locks.insert(number, entry.id);
        Ok(())
    }

    /// The lock entry numbered `number`.
    pub(crate) fn read_lock(&self, number: usize) -> Result<SealedLock, Error> {
        let path = self.lock_path(number);
        let file = std::fs::read(&path).map_err(io_error(&path))?;
        let (id, bytes) = split_body(frame::unframe(Kind::Lock, &file, &path)?, &path)?;
        Ok(SealedLock { id, bytes })
    }

    /// Writes the floor, then deletes the files of `pruned` in that order: a crash in between leaves entries that
    /// the floor counts already, which a replica opening takes in as they were before the prune.
    pub(crate) fn prune(&mut self, pruned: &[Dot], floor: &[u8]) -> Result<(), Error> {
        durable::write(&self.folder.join(FLOOR), &frame::frame(Kind::Floor, floor))?;
        for id in pruned {
            let Some((&number, _)) = self.locks.iter().find(|&(_, kept)| kept == id) else {
                continue;
            };
            let path = self.lock_path(number);
            std::fs::remove_file(&path).map_err(io_error(&path))?;
            self.locks.remove(&number);
        }
        let folder = self.folder.join(LOCKS);
        durable::sync_folder(&folder).map_err(io_error(&folder))
    }

    /// The floor kept, if any.
    pub(crate) fn read_floor(&self) -> Result<Option<Vec<u8>>, Error> {
        read_optional(&self.folder.join(FLOOR), Kind::Floor)
    }

    /// Keeps `sealed` in place of the one before.
    pub(crate) fn write_session(&self, sealed: &[u8]) -> Result<(), Error> {
        durable::write(&self.folder.join(SESSION), &frame::frame(Kind::Session, sealed))
    }

    /// The saved session kept, if any.
    pub(crate) fn read_session(&self) -> Result<Option<Vec<u8>>, Error> {
        read_optional(&self.folder.join(SESSION), Kind::Session)
    }

    /// Forgets the saved session.
    pub(crate) fn remove_session(&self) -> Result<(), Error> {
        let path = self.folder.join(SESSION);
        match std::fs::remove_file(&path) {
            Ok(()) => durable::sync_folder(&self.folder).map_err(io_error(&self.folder)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(source) => Err(Error::Io { path, source }),
        }
    }
}

/// The body of a file that names a thing by its dot: the dot, then `bytes`.
pub(crate) fn body(id: Dot, bytes: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(16 + bytes.len());
    body.extend_from_slice(&id.opening.to_bytes());
    body.extend_from_slice(&id.counter.to_be_bytes());
    body.extend_from_slice(bytes);
    body
}

/// The dot and bytes of a `body` read from `path`.
pub(crate) fn split_body(body: &[u8], path: &Path) -> Result<(Dot, Vec<u8>), Error> {
    let corrupt = || Error::Corrupt {
        path: path.to_owned(),
        reason: "it names no step",
    };
    let (opening, rest) = body.split_first_chunk::<8>().ok_or_else(corrupt)?;
    let (counter, bytes) = rest.split_first_chunk::<8>().ok_or_else(corrupt)?;
    let id = Dot {
        opening: OpeningId::from_random(u64::from_be_bytes(*opening)),
        counter: u64::from_be_bytes(*counter),
    };
    Ok((id, bytes.to_vec()))
}

/// The body of the file of `kind` at `path`, if there is one.
fn read_optional(path: &Path, kind: Kind) -> Result<Option<Vec<u8>>, Error> {
    match std::fs::read(path) {
        Ok(file) => Ok(Some(frame::unframe(kind, &file, path)?.to_vec())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::Io {
            path: path.to_owned(),
            source,
        }),
    }
}

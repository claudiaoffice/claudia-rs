//! Writing a file so that a crash at any point leaves either the old file or the new one, whole (coding standards
//! §13): a temporary file beside it, flushed, renamed into place, and the folder flushed. As
//! `claudia-document-file` writes its own files.

use std::fs::{File, TryLockError};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::Error;
use crate::error::io_error;

/// Writes `bytes` to `path` atomically and durably, making its folder if it is missing.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    write_with(File::options().write(true).create(true).truncate(true), path, bytes)
}

/// As [`write`], the file readable by its owner only, as one that holds a key: from the moment it is made. On Windows it
/// is as the folder it is in, and a person's own folders are closed to others there.
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    // One left by a crash keeps the rights it was made with.
    match std::fs::remove_file(temporary(path)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(io_error(path)(error)),
        _ => {}
    }
    write_with(only_the_owners().create_new(true), path, bytes)
}

/// How a file is made that its owner alone may read and write.
fn only_the_owners() -> std::fs::OpenOptions {
    let mut options = File::options();
    options.write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
}

/// Writes `bytes` to `path` atomically and durably, its temporary file opened with `options`.
fn write_with(options: &std::fs::OpenOptions, path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let path = &std::path::absolute(path).map_err(io_error(path))?;
    let folder = path.parent().unwrap_or(path);
    make_folder(folder)?;
    let temporary = temporary(path);
    let mut file = options.open(&temporary).map_err(io_error(&temporary))?;
    file.write_all(bytes).map_err(io_error(&temporary))?;
    file.sync_all().map_err(io_error(&temporary))?;
    drop(file);
    std::fs::rename(&temporary, path).map_err(io_error(path))?;
    sync_folder(folder).map_err(io_error(folder))
}

/// Makes `folder` and the folders above it where they are missing, and flushes the folder that holds each one made,
/// so that a file written in it is not lost with a folder's own entry.
pub(crate) fn make_folder(folder: &Path) -> Result<(), Error> {
    if folder.is_dir() {
        return Ok(());
    }
    // Absolute, so that every folder but the root, which is there, has one that holds it.
    let folder = std::path::absolute(folder).map_err(io_error(folder))?;
    let parent = folder.parent().unwrap_or(&folder);
    make_folder(parent)?;
    // Not `create_dir`: another program's thread may make it at the same time.
    std::fs::create_dir_all(&folder).map_err(io_error(&folder))?;
    sync_folder(parent).map_err(io_error(parent))
}

/// Locks the file at `path` for this program, made if it is missing, until the file returned is dropped or the program
/// ends; `None` when another program holds the lock.
pub(crate) fn lock(path: &Path) -> Result<Option<File>, Error> {
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(io_error(path))?;
    match lock.try_lock() {
        Ok(()) => Ok(Some(lock)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(source)) => Err(io_error(path)(source)),
    }
}

/// The temporary file beside `path`: its whole name and `.tmp`, so that `settings.toml` and a `settings` file
/// never share one.
fn temporary(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

/// Flushing a folder, so that a rename in it is on the disk: Unix allows opening a folder to flush it.
#[cfg(unix)]
pub(crate) fn sync_folder(folder: &Path) -> std::io::Result<()> {
    File::open(folder)?.sync_all()
}

/// Flushing a folder, so that a rename in it is on the disk: Windows cannot open a folder as a file; its rename is
/// on the disk once the call returns.
#[cfg(not(unix))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "the same signature as on Unix, where flushing a folder can fail"
)]
pub(crate) fn sync_folder(_folder: &Path) -> std::io::Result<()> {
    Ok(())
}

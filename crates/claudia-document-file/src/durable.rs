//! Writing a file so that a crash at any point leaves either the old state or the new one, whole (coding standards
//! §13): write a temporary file beside it, flush it to the disk, rename it into place, flush the folder.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::{Error, io_error};

/// The ending of a temporary file: one a crash left behind is no part of the store.
pub(crate) const TEMPORARY: &str = "tmp";

/// The temporary file beside `path` that its atomic write goes through: its name with `.tmp` after it.
pub(crate) fn temporary(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".");
    name.push(TEMPORARY);
    path.with_file_name(name)
}

/// Deletes the temporary file of `path` a crash left, if any.
pub(crate) fn remove_temporary(path: &Path) -> Result<(), Error> {
    let temporary = temporary(path);
    match std::fs::remove_file(&temporary) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(io_error(&temporary)(error)),
        _ => Ok(()),
    }
}

/// Writes `bytes` to `path` atomically and durably: when it returns, the file is on the disk, whole.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let temporary = temporary(path);
    let mut file = File::create(&temporary).map_err(io_error(&temporary))?;
    file.write_all(bytes).map_err(io_error(&temporary))?;
    file.sync_all().map_err(io_error(&temporary))?;
    drop(file);
    std::fs::rename(&temporary, path).map_err(io_error(path))?;
    sync_parent(path)
}

/// Flushes the folder that holds `path`, so that a rename or a deletion in it is on the disk.
pub(crate) fn sync_parent(path: &Path) -> Result<(), Error> {
    let folder = parent(path);
    sync_folder(&folder).map_err(io_error(&folder))
}

/// The folder that holds `path`: `.` for a name alone.
fn parent(path: &Path) -> PathBuf {
    match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

/// Makes the folder that holds `path` where it is missing, and flushes the folder that holds that one.
pub(crate) fn make_parent(path: &Path) -> Result<(), Error> {
    let folder = parent(path);
    if !folder.is_dir() {
        std::fs::create_dir_all(&folder).map_err(io_error(&folder))?;
        sync_parent(&folder)?;
    }
    Ok(())
}

/// The `length` bytes of `file` at `offset`, read without moving where the file's writes go.
pub(crate) fn read_at(file: &File, offset: u64, length: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = vec![0; usize::try_from(length).map_err(std::io::Error::other)?];
    platform::read_exact_at(file, &mut bytes, offset)?;
    Ok(bytes)
}

/// Makes `parts` in `folder`, and `folder` itself, where they are missing, and flushes `folder` and the folder that
/// holds it, so that a file written in a new folder is not lost with the folder's own entry. Folders above those, if
/// made, are not flushed: a document is made in a folder that is there.
pub(crate) fn make_folders(folder: &Path, parts: &[&str]) -> Result<(), Error> {
    for part in parts {
        let path = folder.join(part);
        std::fs::create_dir_all(&path).map_err(io_error(&path))?;
    }
    // A relative folder of one part is held by the current folder, `.`; its parent is the empty path.
    let rooted = Path::new(".").join(folder);
    for flushed in [rooted.as_path(), rooted.parent().unwrap_or(&rooted)] {
        sync_folder(flushed).map_err(io_error(flushed))?;
    }
    Ok(())
}

/// Flushing a folder, so that a rename in it is on the disk: Unix allows opening a folder to flush it.
pub(crate) use platform::sync_folder;

#[cfg(unix)]
mod platform {
    use std::fs::File;
    use std::os::unix::fs::FileExt;
    use std::path::Path;

    pub(crate) fn sync_folder(folder: &Path) -> std::io::Result<()> {
        File::open(folder)?.sync_all()
    }

    pub(crate) fn read_exact_at(file: &File, bytes: &mut [u8], offset: u64) -> std::io::Result<()> {
        file.read_exact_at(bytes, offset)
    }
}

/// Flushing a folder, so that a rename in it is on the disk: Windows cannot open a folder as a file; its rename is
/// flushed with the file system's journal.
#[cfg(not(unix))]
mod platform {
    use std::path::Path;

    #[expect(
        clippy::unnecessary_wraps,
        reason = "the same signature as on Unix, where flushing a folder can fail"
    )]
    pub(crate) fn sync_folder(_folder: &Path) -> std::io::Result<()> {
        Ok(())
    }

    /// Reads at `offset` until `bytes` is full: Windows reads at an offset by moving the file's position, which
    /// appends do not use.
    pub(crate) fn read_exact_at(file: &std::fs::File, mut bytes: &mut [u8], mut offset: u64) -> std::io::Result<()> {
        use std::os::windows::fs::FileExt;
        while !bytes.is_empty() {
            match file.seek_read(bytes, offset)? {
                0 => return Err(std::io::ErrorKind::UnexpectedEof.into()),
                read => {
                    bytes = &mut bytes[read..];
                    offset += read as u64;
                }
            }
        }
        Ok(())
    }
}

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

/// Makes the file `path` with `bytes`, durably. Not atomically: a crash can leave it with a part of them, as a rename
/// into place would take the name from a file already there.
///
/// # Errors
///
/// When something has the name already, which is left as it is; and when the file cannot be written.
pub(crate) fn write_new(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let mut file = File::create_new(path).map_err(io_error(path))?;
    file.write_all(bytes).map_err(io_error(path))?;
    file.sync_all().map_err(io_error(path))?;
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

/// The `length` bytes of `file` at `offset`, read without moving where the file's writes go.
pub(crate) fn read_at(file: &File, offset: u64, length: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = vec![0; usize::try_from(length).map_err(std::io::Error::other)?];
    platform::read_exact_at(file, &mut bytes, offset)?;
    Ok(bytes)
}

/// Writes all of `bytes` to `file` at `offset`, without moving where the file's reads go.
pub(crate) fn write_at(file: &File, bytes: &[u8], offset: u64) -> std::io::Result<()> {
    platform::write_all_at(file, bytes, offset)
}

/// Flushing a folder, so that a rename in it is on the disk: Unix allows opening a folder to flush it.
pub(crate) use platform::sync_folder;

/// Whether `path` still leads to `file`, open since before: not when another took its place; `None` when nothing is there.
pub(crate) use platform::leads_to;

#[cfg(unix)]
mod platform {
    use std::fs::File;
    use std::os::unix::fs::{FileExt, MetadataExt};
    use std::path::Path;

    pub(crate) fn sync_folder(folder: &Path) -> std::io::Result<()> {
        File::open(folder)?.sync_all()
    }

    pub(crate) fn leads_to(path: &Path, file: &File) -> std::io::Result<Option<bool>> {
        let there = match std::fs::metadata(path) {
            Ok(there) => there,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let open = file.metadata()?;
        Ok(Some((there.dev(), there.ino()) == (open.dev(), open.ino())))
    }

    pub(crate) fn read_exact_at(file: &File, bytes: &mut [u8], offset: u64) -> std::io::Result<()> {
        file.read_exact_at(bytes, offset)
    }

    pub(crate) fn write_all_at(file: &File, bytes: &[u8], offset: u64) -> std::io::Result<()> {
        file.write_all_at(bytes, offset)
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

    /// The standard library cannot ask Windows yet which file it is.
    pub(crate) fn leads_to(path: &Path, file: &std::fs::File) -> std::io::Result<Option<bool>> {
        use std::os::windows::fs::OpenOptionsExt;
        // Opened for neither reading nor writing, which no other program's use of the file refuses.
        let there = match std::fs::File::options().access_mode(0).open(path) {
            Ok(there) => winapi_util::file::information(&there)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let open = winapi_util::file::information(file)?;
        let same_volume = there.volume_serial_number() == open.volume_serial_number();
        Ok(Some(same_volume && there.file_index() == open.file_index()))
    }

    pub(crate) use {windows_read_exact_at as read_exact_at, windows_write_all_at as write_all_at};

    /// Reads at `offset` until `bytes` is full: Windows reads at an offset by moving the file's position, which the
    /// writes, each at an offset of its own, do not use.
    pub(crate) fn windows_read_exact_at(
        file: &std::fs::File,
        mut bytes: &mut [u8],
        mut offset: u64,
    ) -> std::io::Result<()> {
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

    /// Writes at `offset` until all of `bytes` is written.
    pub(crate) fn windows_write_all_at(file: &std::fs::File, mut bytes: &[u8], mut offset: u64) -> std::io::Result<()> {
        use std::os::windows::fs::FileExt;
        while !bytes.is_empty() {
            match file.seek_write(bytes, offset)? {
                0 => return Err(std::io::ErrorKind::WriteZero.into()),
                written => {
                    bytes = &bytes[written..];
                    offset += written as u64;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_named_alone_is_in_the_current_folder() {
        assert_eq!(parent(Path::new("document.jsonl")), PathBuf::from("."));
        assert_eq!(parent(Path::new("a/document.jsonl")), PathBuf::from("a"));
        assert_eq!(
            temporary(Path::new("a/document.jsonl")),
            PathBuf::from("a/document.jsonl.tmp")
        );
    }

    /// Where it cannot be told whether the name leads to the file, that is said, not taken for a changed file.
    #[cfg(unix)]
    #[test]
    fn a_path_that_cannot_be_followed_is_an_error_and_a_missing_one_is_none() {
        let folder = std::env::temp_dir().join(format!("claudia-document-file-leads-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("file");
        let file = File::create(&path).unwrap();
        let there = leads_to(&path, &file).unwrap();
        let missing = leads_to(&folder.join("missing"), &file).unwrap();
        let through_a_file = leads_to(&path.join("inside"), &file);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!((there, missing), (Some(true), None));
        assert!(through_a_file.is_err());
    }
}

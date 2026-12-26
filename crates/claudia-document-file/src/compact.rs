//! Compaction of a document's file (D3087): at opening, when its dead lines pass 1 MiB and a quarter of it, or hold a
//! dropped key slot, its live
//! lines are copied byte for byte, in order, to a temporary file, which is flushed and renamed over the file.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use crate::index::Index;
use crate::{Error, durable, record};

/// How many dead bytes a file must have before it is compacted, at the least.
const LEAST_DEAD: u64 = 1 << 20;

/// Whether a file of `length` bytes, with the live lines `index`, is worth compacting: also for one key slot that was
/// dropped, whatever the size, so that the file no longer opens by an old password or a used code (D3203).
pub(crate) fn is_worth_it(index: &Index, length: u64) -> bool {
    index.holds_a_dropped_key_slot || index.dead > LEAST_DEAD && index.dead > length / 4
}

/// Writes the first line and the live lines of `file`, at `path`, to a temporary file, and renames it over the file.
/// The file is a person's (D3223): a link at `path` stays, and the file it leads to is replaced; who may read it stays too.
/// Whether it renamed it, and flushed the folder: then the file must be opened anew, as `file` is the one replaced. A
/// failure before the rename leaves the file as it was; a temporary file it could not delete goes at the next opening.
///
/// # Errors
///
/// When the folder cannot be flushed after the rename: a power cut could then bring the old file back, without the
/// lines a store on the new one wrote, so no store may be handed out on it.
pub(crate) fn compact(path: &Path, file: &File, index: &Index) -> Result<bool, Error> {
    let Ok(path) = &std::fs::canonicalize(path) else {
        return Ok(false);
    };
    let temporary = durable::temporary(path);
    if copy(file, index, &temporary).is_err() {
        let _ = std::fs::remove_file(&temporary);
        return Ok(false);
    }
    // The person may have put another file there meanwhile (D3223).
    let replaced = matches!(durable::leads_to(path, file), Ok(Some(true))) && std::fs::rename(&temporary, path).is_ok();
    if !replaced {
        let _ = std::fs::remove_file(&temporary);
        return Ok(false);
    }
    durable::sync_parent(path)?;
    Ok(true)
}

/// Copies the first line, which opening found to be this format's, and the live lines of `file` to `temporary`,
/// flushed.
fn copy(file: &File, index: &Index, temporary: &Path) -> std::io::Result<()> {
    let made = File::create(temporary)?;
    // Before anything is in it that others may not read.
    made.set_permissions(file.metadata()?.permissions())?;
    let mut writer = BufWriter::new(made);
    writer.write_all(record::header(record::DOCUMENT).as_bytes())?;
    for place in index.live() {
        writer.write_all(&durable::read_at(file, place.offset, place.length)?)?;
    }
    writer
        .into_inner()
        .map_err(std::io::IntoInnerError::into_error)?
        .sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder for one test, emptied first.
    fn folder(test: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("claudia-document-file-compact-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A compaction that cannot write its temporary file, here as its folder is missing, is no error: the file is left
    /// as it was.
    #[test]
    fn a_compaction_that_cannot_write_its_temporary_file_does_nothing() {
        let folder = folder("no-temporary");
        let file = File::create(folder.join("document.jsonl")).unwrap();
        let compacted = compact(&folder.join("missing").join("document.jsonl"), &file, &Index::default());
        assert!(matches!(compacted, Ok(false)));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// Nor is it one when the folder is there, but something in the temporary file's place cannot be written to.
    #[test]
    fn a_compaction_whose_temporary_file_cannot_be_made_leaves_the_file_as_it_was() {
        let folder = folder("temporary-taken");
        let path = folder.join("document.jsonl");
        std::fs::write(&path, b"as it was").unwrap();
        std::fs::create_dir(durable::temporary(&path)).unwrap();
        let file = File::open(&path).unwrap();
        assert!(matches!(compact(&path, &file, &Index::default()), Ok(false)));
        assert_eq!(std::fs::read(&path).unwrap(), b"as it was");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// A compaction whose rename fails, here as a folder is in the file's place, is no error either, and leaves no temporary file.
    #[test]
    fn a_compaction_whose_rename_fails_does_nothing() {
        let folder = folder("no-rename");
        let file = File::create(folder.join("other")).unwrap();
        let path = folder.join("document.jsonl");
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("inside"), b"").unwrap();
        assert!(matches!(compact(&path, &file, &Index::default()), Ok(false)));
        assert!(path.join("inside").exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    fn worth_it(dead: u64, length: u64) -> bool {
        is_worth_it(
            &Index {
                dead,
                ..Index::default()
            },
            length,
        )
    }

    /// Dead lines must pass both bounds, by a byte at the least: 1 MiB, and a quarter of the file.
    #[test]
    fn a_file_is_worth_compacting_once_its_dead_lines_pass_a_mebibyte_and_a_quarter_of_it() {
        assert!(!worth_it(1_048_576, 2_000_000));
        assert!(worth_it(1_048_577, 2_000_000));
        assert!(!worth_it(2_000_000, 8_000_000));
        assert!(worth_it(2_000_001, 8_000_000));
    }
}

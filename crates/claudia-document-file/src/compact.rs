//! Compaction of a document's file (D3087): at opening, when its dead lines pass 1 MiB and a quarter of it, its live
//! lines are copied byte for byte, in order, to a temporary file, which is flushed and renamed over the file.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use crate::index::Index;
use crate::{durable, record};

/// How many dead bytes a file must have before it is compacted, at the least.
const LEAST_DEAD: u64 = 1 << 20;

/// Whether a file of `length` bytes, with the live lines `index`, is worth compacting.
pub(crate) fn is_worth_it(index: &Index, length: u64) -> bool {
    index.dead > LEAST_DEAD && index.dead > length / 4
}

/// Writes the first line and the live lines of `file`, at `path`, to a temporary file, and renames it over the file.
/// Whether it renamed it: then the file must be opened anew, as `file` is the one replaced, even if flushing the folder
/// failed after the rename. A failure before leaves the file as it was; a temporary file it leaves is deleted at the
/// next opening.
pub(crate) fn compact(path: &Path, file: &File, index: &Index) -> bool {
    let temporary = durable::temporary(path);
    if copy(file, index, &temporary).is_err() {
        let _ = std::fs::remove_file(&temporary);
        return false;
    }
    let renamed = std::fs::rename(&temporary, path).is_ok();
    if renamed {
        // The file is the compacted one whether or not the rename is on the disk yet; were it not, the old file comes
        // back after a crash, whole.
        let _ = durable::sync_parent(path);
    }
    renamed
}

/// Copies the first line, which opening found to be this format's, and the live lines of `file` to `temporary`,
/// flushed.
fn copy(file: &File, index: &Index, temporary: &Path) -> std::io::Result<()> {
    let mut writer = BufWriter::new(File::create(temporary)?);
    writer.write_all(record::header(record::DOCUMENT).as_bytes())?;
    for place in index.live() {
        writer.write_all(&durable::read_at(file, place.offset, place.length)?)?;
    }
    writer
        .into_inner()
        .map_err(std::io::IntoInnerError::into_error)?
        .sync_all()
}

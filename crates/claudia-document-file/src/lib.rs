//! Where a document is kept on disk. For now this is the unencrypted store, [`JsonLinesStore`]: one file of JSON
//! Lines per document, readable with `jq`, appended to, each line checked by a CRC (D3087), and its saved session in a
//! file beside it (D3088). M9 brings the encrypted document file beside it, behind the same trait, [`Store`] (D3035).
//!
//! [`Store`]: claudia_core::storage::Store

mod base64;
mod compact;
mod crc;
mod durable;
mod error;
mod guard;
mod index;
mod json_lines;
mod reading;
mod record;
mod session;

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use claudia_core::replication::Dot;

pub use error::Error;
pub(crate) use error::io_error;
pub use json_lines::{FileAt, FileState, JsonLinesStore};
pub use reading::read;
pub use record::FORMAT as FILE_FORMAT;

/// Whether the file at `file` ends with a whole line. One that does not was cut short by a crash, or is still being
/// copied (D3225).
///
/// # Errors
///
/// When the file cannot be read.
pub fn ends_whole(file: &Path) -> Result<bool, Error> {
    let opened = File::open(file).map_err(io_error(file))?;
    let length = opened.metadata().map_err(io_error(file))?.len();
    if length == 0 {
        return Ok(false);
    }
    let last = durable::read_at(&opened, length - 1, 1).map_err(io_error(file))?;
    Ok(last == b"\n")
}

/// The id of the first step in the document's file at `file`, which is the document's own (D3110), without opening its
/// store: reads no further than that step. `None` when the file has no whole step yet, as a crash leaves one that was
/// being made.
///
/// # Errors
///
/// When the file cannot be read, is of a newer format, is not a document's file, or is damaged before its first step.
pub fn first_step(file: &Path) -> Result<Option<Dot>, Error> {
    let reader = BufReader::new(File::open(file).map_err(io_error(file))?);
    index::first_step(reader, file)
}

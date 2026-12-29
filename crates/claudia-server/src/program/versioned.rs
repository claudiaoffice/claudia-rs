//! The program's own small files: TOML that names its format first (coding standards §4), so that a newer one is
//! refused and left as it is.

use std::path::Path;

use claudia_core::replication::OpeningId;
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::durable;
use crate::Error;
use crate::error::io_error;

/// The format of every file the program writes in its data folder.
pub(crate) const FORMAT: i64 = 1;

/// The contents of the file at `path`, or `None` when there is none.
///
/// # Errors
///
/// When it cannot be read, names a newer format, or is not what `T` reads.
pub(crate) fn read<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, Error> {
    let Some(table) = read_table(path)? else {
        return Ok(None);
    };
    table
        .try_into()
        .map(Some)
        .map_err(|error| corrupt(path, error.to_string()))
}

/// The table in the file at `path`, its format checked and taken out, or `None` when there is no file. Not generic,
/// so that its checks are one function whatever the file holds.
fn read_table(path: &Path) -> Result<Option<toml::Table>, Error> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(io_error(path)(error)),
    };
    let corrupt = |reason: String| corrupt(path, reason);
    let mut table: toml::Table = toml::from_str(&text).map_err(|error| corrupt(error.to_string()))?;
    match table.remove("format") {
        Some(toml::Value::Integer(FORMAT)) => {}
        Some(toml::Value::Integer(found)) if found > FORMAT => {
            return Err(Error::NewerFormat {
                path: path.to_path_buf(),
                found,
            });
        }
        _ => return Err(corrupt(format!("no format {FORMAT}"))),
    }
    Ok(Some(table))
}

/// Writes `contents` to `path` atomically, with the format first.
///
/// # Errors
///
/// When the file cannot be written.
pub(crate) fn write<T: Serialize>(path: &Path, contents: &T) -> Result<(), Error> {
    durable::write(path, text_of(path, contents)?.as_bytes())
}

/// As [`write`], the file readable by its owner only, as one that holds a key.
///
/// # Errors
///
/// When the file cannot be written.
pub(crate) fn write_private<T: Serialize>(path: &Path, contents: &T) -> Result<(), Error> {
    durable::write_private(path, text_of(path, contents)?.as_bytes())
}

/// `contents`, to be written to `path`, with the format first.
fn text_of<T: Serialize>(path: &Path, contents: &T) -> Result<String, Error> {
    let body = toml::to_string(contents).map_err(|error| corrupt(path, error.to_string()))?;
    Ok(format!("format = {FORMAT}\n{body}"))
}

/// An id as 16 hexadecimal digits, from its 8 bytes, the most significant first.
pub(super) fn hex_of(bytes: [u8; 8]) -> String {
    format!("{:016x}", u64::from_be_bytes(bytes))
}

/// The number written as 16 hexadecimal digits in the file at `path`.
pub(super) fn hex(path: &Path, digits: &str) -> Result<u64, Error> {
    let not_an_id = || corrupt(path, format!("not an id of 16 hexadecimal digits: {digits:?}"));
    if digits.len() != 16 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return Err(not_an_id());
    }
    u64::from_str_radix(digits, 16).map_err(|_| not_an_id())
}

/// The opening id written as `digits` in the file at `path`.
pub(super) fn opening(path: &Path, digits: &str) -> Result<OpeningId, Error> {
    let not_an_id = |_| corrupt(path, format!("not an id of 32 hexadecimal digits: {digits:?}"));
    digits.parse().map_err(not_an_id)
}

/// The file at `path` is not what the program reads or writes, for `reason`.
pub(super) fn corrupt(path: &Path, reason: String) -> Error {
    Error::Corrupt {
        path: path.to_path_buf(),
        reason,
    }
}

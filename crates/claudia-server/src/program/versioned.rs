//! The program's own small files: TOML that names its format first (coding standards §4), so that a newer one is
//! refused and left as it is.

use std::path::Path;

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
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(io_error(path)(error)),
    };
    let corrupt = |reason: String| Error::Corrupt {
        path: path.to_path_buf(),
        reason,
    };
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
    table.try_into().map(Some).map_err(|error| corrupt(error.to_string()))
}

/// Writes `contents` to `path` atomically, with the format first.
///
/// # Errors
///
/// When the file cannot be written.
pub(crate) fn write<T: Serialize>(path: &Path, contents: &T) -> Result<(), Error> {
    let body = toml::to_string(contents).map_err(|error| Error::Corrupt {
        path: path.to_path_buf(),
        reason: error.to_string(),
    })?;
    durable::write(path, format!("format = {FORMAT}\n{body}").as_bytes())
}

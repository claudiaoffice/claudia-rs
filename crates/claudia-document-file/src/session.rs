//! The saved session, in a file of its own beside the document's file, never in it (D3088): one JSON object naming
//! its format, with the sealed session in base64, written atomically in place of the one before.

use std::path::{Path, PathBuf};

use claudia_core::replication::AuthorId;
use serde::{Deserialize, Serialize};

use crate::record::{self, FORMAT};
use crate::{Error, base64, durable, io_error};

/// The kind the session file names.
const KIND: &str = "saved-session";

/// The session file's fields.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionFile {
    claudia: u16,
    kind: String,
    b: String,
}

/// Where the saved session of `author` is, when those of a document are at `sessions`: the author's id, as 16 hexadecimal
/// digits, after that name.
pub(crate) fn path_of(sessions: &Path, author: AuthorId) -> PathBuf {
    let mut name = sessions.file_name().unwrap_or_default().to_owned();
    name.push(format!("-{:016x}", author.0));
    sessions.with_file_name(name)
}

/// Keeps `sealed` at `path`, in place of the one before.
pub(crate) fn write(path: &Path, sealed: &[u8]) -> Result<(), Error> {
    let file = SessionFile {
        claudia: FORMAT,
        kind: KIND.to_owned(),
        b: base64::encode(sealed),
    };
    // Numbers and strings always serialise.
    let mut text = serde_json::to_string(&file).unwrap_or_default();
    text.push('\n');
    durable::write(path, text.as_bytes())
}

/// The saved session kept at `path`, if any.
pub(crate) fn read(path: &Path) -> Result<Option<Vec<u8>>, Error> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(io_error(path)(source)),
    };
    record::check_format(&bytes, path)?;
    serde_json::from_slice::<SessionFile>(&bytes)
        .ok()
        .filter(|file| file.claudia == FORMAT && file.kind == KIND)
        .and_then(|file| base64::decode(&file.b))
        .map(Some)
        .ok_or_else(|| Error::Corrupt {
            path: path.to_owned(),
            reason: "it is not a saved session of this store",
        })
}

/// Forgets the saved session at `path`, if any.
pub(crate) fn remove(path: &Path) -> Result<(), Error> {
    match std::fs::remove_file(path) {
        Ok(()) => durable::sync_parent(path),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(io_error(path)(source)),
    }
}

//! The frame every file of the store has: what it is, its format version, and how long its body is, so that a file
//! cut short is seen and a file of a newer format refused (coding standards §4, §13).

use std::path::Path;

use crate::Error;

/// The format of the files this version writes and reads.
pub const FILE_FORMAT: u16 = 1;

/// What a file holds, named by its first four bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A sealed step.
    Step,
    /// A blob.
    Blob,
}

impl Kind {
    const fn magic(self) -> [u8; 4] {
        match self {
            Self::Step => *b"cdst",
            Self::Blob => *b"cdbl",
        }
    }
}

/// Magic, format version, body length.
const HEADER: usize = 4 + 2 + 8;

/// `body` framed as a file of `kind`.
pub(crate) fn frame(kind: Kind, body: &[u8]) -> Vec<u8> {
    let mut file = Vec::with_capacity(HEADER + body.len());
    file.extend_from_slice(&kind.magic());
    file.extend_from_slice(&FILE_FORMAT.to_le_bytes());
    file.extend_from_slice(&(body.len() as u64).to_le_bytes());
    file.extend_from_slice(body);
    file
}

/// The body of `file`, read from `path`, which must be a file of `kind` in this format, whole.
pub(crate) fn unframe<'file>(kind: Kind, file: &'file [u8], path: &Path) -> Result<&'file [u8], Error> {
    let torn = || Error::Torn { path: path.to_owned() };
    let (magic, rest) = file.split_first_chunk::<4>().ok_or_else(torn)?;
    if *magic != kind.magic() {
        return Err(Error::Corrupt {
            path: path.to_owned(),
            reason: "it is not a file of this store",
        });
    }
    let (version, rest) = rest.split_first_chunk::<2>().ok_or_else(torn)?;
    match u16::from_le_bytes(*version) {
        FILE_FORMAT => {}
        found if found > FILE_FORMAT => {
            return Err(Error::NewerFormat {
                path: path.to_owned(),
                found,
            });
        }
        _ => {
            return Err(Error::Corrupt {
                path: path.to_owned(),
                reason: "it names no format",
            });
        }
    }
    let (length, body) = rest.split_first_chunk::<8>().ok_or_else(torn)?;
    if u64::from_le_bytes(*length) != body.len() as u64 {
        return Err(torn());
    }
    Ok(body)
}

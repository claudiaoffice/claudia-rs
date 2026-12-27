//! Why the store failed.

use std::path::{Path, PathBuf};

use crate::FILE_FORMAT;

/// How to turn a failure of the file system at `path` into an [`Error`].
pub(crate) fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> Error + use<> {
    let path = path.to_owned();
    move |source| Error::Io { path, source }
}

/// Why the store failed. Each names the file or folder.
#[derive(Debug)]
pub enum Error {
    /// The file system failed.
    Io {
        /// The file or folder.
        path: PathBuf,
        /// What the system said.
        source: std::io::Error,
    },
    /// The file was written in a newer format than this version reads. It is left as it is.
    NewerFormat {
        /// The file.
        path: PathBuf,
        /// The format it names.
        found: u16,
    },
    /// The file was written by an older version, in a format this one no longer reads. Before the first release no document
    /// is brought over (D3203). It is left as it is.
    OlderFormat {
        /// The file.
        path: PathBuf,
        /// The format it names.
        found: u16,
    },
    /// A line of the document's file is damaged: it is not a whole record with its CRC right, and another line comes
    /// after it, so it is no torn tail a crash left, which is one line at the most. The file is refused, never
    /// repaired.
    Damaged {
        /// The file.
        path: PathBuf,
        /// The line's number, from 1 for the first line.
        line: usize,
    },
    /// A flush failed earlier: the store writes nothing more, and the file is opened again only after the program
    /// restarts, as the system may still hold the failed line in its cache.
    Failed {
        /// The file.
        path: PathBuf,
    },
    /// Somebody else changed, replaced, renamed or deleted the file since the store wrote it: the store writes nothing
    /// into it, and cuts nothing off (D3223).
    Changed {
        /// The file.
        path: PathBuf,
    },
    /// Another store in this program has the file open: two would each cut off the other's lines.
    AlreadyOpen {
        /// The file.
        path: PathBuf,
    },
    /// The caller asked for what a store refuses, such as a step it holds already: the file is as it was, and fine.
    Refused {
        /// The file.
        path: PathBuf,
        /// What was asked.
        reason: &'static str,
    },
    /// The file or folder is not what this store writes.
    Corrupt {
        /// The file or folder.
        path: PathBuf,
        /// What is wrong.
        reason: &'static str,
    },
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
            Self::NewerFormat { path, found } => write!(
                formatter,
                "{}: the file is in format {found}, newer than format {FILE_FORMAT} that this version reads",
                path.display()
            ),
            Self::OlderFormat { path, found } => write!(
                formatter,
                "{}: an older version of claudia made this file, in format {found}; this version reads format {FILE_FORMAT} only",
                path.display()
            ),
            Self::Damaged { path, line } => write!(formatter, "{}: line {line} is damaged", path.display()),
            Self::Failed { path } => write!(
                formatter,
                "{}: a flush failed, so the store writes nothing more until the program restarts",
                path.display()
            ),
            Self::Changed { path } => write!(
                formatter,
                "{}: the file is not as claudia left it: it was moved, or holds what claudia did not write",
                path.display()
            ),
            Self::AlreadyOpen { path } => write!(formatter, "{}: the file is open already", path.display()),
            Self::Refused { path, reason } => write!(formatter, "{}: {reason}; the file is as it was", path.display()),
            Self::Corrupt { path, reason } => write!(formatter, "{}: {reason}", path.display()),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::NewerFormat { .. }
            | Self::OlderFormat { .. }
            | Self::Damaged { .. }
            | Self::Failed { .. }
            | Self::Changed { .. }
            | Self::AlreadyOpen { .. }
            | Self::Refused { .. }
            | Self::Corrupt { .. } => None,
        }
    }
}

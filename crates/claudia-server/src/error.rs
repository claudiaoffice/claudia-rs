//! The program's errors (coding standards §6).

use std::path::{Path, PathBuf};

/// What went wrong when the program started or kept its files.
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
        found: i64,
    },
    /// The file is not what this program writes.
    Corrupt {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        reason: String,
    },
    /// The system gave no random numbers.
    NoRandomness(getrandom::Error),
    /// Another program holds the data folder (D3084).
    Locked {
        /// The data folder.
        path: PathBuf,
    },
    /// A document's id that is not made only of letters, digits, `-` and `_`, so that it could name another folder.
    NotADocumentId,
    /// The port could not be taken.
    Bind {
        /// The address asked for.
        address: std::net::SocketAddr,
        /// What the system said.
        source: std::io::Error,
    },
    /// Serving the web build and the `WebSocket`s failed.
    Serve(std::io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::NewerFormat { path, found } => {
                write!(f, "{}: format {found} is newer than this program reads", path.display())
            }
            Self::Corrupt { path, reason } => write!(f, "{}: {reason}", path.display()),
            Self::NoRandomness(source) => write!(f, "no random numbers: {source}"),
            Self::Locked { path } => write!(
                f,
                "{}: another claudia program uses this data folder; stop it, or give this one another folder",
                path.display()
            ),
            Self::NotADocumentId => write!(f, "not a document's id"),
            Self::Bind { address, source } => write!(f, "cannot serve at {address}: {source}"),
            Self::Serve(source) => write!(f, "serving failed: {source}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } | Self::Bind { source, .. } | Self::Serve(source) => Some(source),
            Self::NoRandomness(source) => Some(source),
            Self::NewerFormat { .. } | Self::Corrupt { .. } | Self::Locked { .. } | Self::NotADocumentId => None,
        }
    }
}

/// Turns an I/O error on `path` into the program's.
pub(crate) fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> Error + '_ {
    move |source| Error::Io {
        path: path.to_path_buf(),
        source,
    }
}

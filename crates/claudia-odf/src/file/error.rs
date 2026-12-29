//! Why a file cannot be opened.

use std::fmt;

use claudia_office_package::Error;

use super::OdfKind;

/// Why a file cannot be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum OpenError {
    /// It is no `OpenDocument` file: a picture, a Word file, with a password or without.
    NotAnOdfFile,
    /// It is an `OpenDocument` file of another kind than the one asked for.
    OtherKind(OdfKind),
    /// It is an `OpenDocument` file of this kind, saved as a single XML file (`.fodt`, `.fods`, `.fodp`).
    Flat(OdfKind),
    /// It is one, or could be, but cannot be read: it is damaged, protected with a password or too large.
    Unreadable(Error),
}

impl From<Error> for OpenError {
    fn from(error: Error) -> Self {
        Self::Unreadable(error)
    }
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAnOdfFile => f.write_str("the file is not an OpenDocument file"),
            Self::OtherKind(kind) => write!(f, "the file is an OpenDocument file of another kind: {kind}"),
            Self::Flat(kind) => write!(f, "the file is an OpenDocument file in a single XML file: {kind}"),
            Self::Unreadable(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for OpenError {}

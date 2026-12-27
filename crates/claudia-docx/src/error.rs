//! Why a file cannot be opened as a Word file.

use std::fmt;

use claudia_office_package::Error;

/// Why a file cannot be opened as a Word file.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum OpenError {
    /// It is something else: a picture, a workbook, a text of another program. A Word file from before 2007 (`.doc`) is
    /// something else too.
    NotAWordFile,
    /// It is one, or could be, but cannot be read: it is damaged, protected with a password or too large.
    Unreadable(Error),
}

impl From<Error> for OpenError {
    fn from(error: Error) -> Self {
        match error {
            Error::NotAPackage => Self::NotAWordFile,
            other => Self::Unreadable(other),
        }
    }
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAWordFile => f.write_str("the file is not a Word file"),
            Self::Unreadable(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for OpenError {}

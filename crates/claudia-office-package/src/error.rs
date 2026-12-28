//! Why a file could not be read or written.

use std::{fmt, io};

/// Why a file could not be read or written.
///
/// The reasons are for developers and may quote the file: do not show them to people, and do not log them.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The file is something else than a package: not a zip, or an Office file from before 2007.
    NotAPackage,
    /// The file is a package, but broken.
    Damaged {
        /// The part that is broken; `None` for the package itself.
        part: Option<String>,
        /// What is wrong with it.
        reason: String,
    },
    /// The file can only be read with a password.
    PasswordProtected,
    /// The file is beyond a limit.
    TooLarge(Limit),
    /// The stop signal of the limits said to stop.
    Stopped,
    /// The package has no part of this name.
    NoSuchPart(String),
    /// What was to be written cannot stand in the file.
    CannotWrite(String),
    /// The program asked the XML reader or writer for something at the wrong time. A mistake in the program, not in
    /// the file.
    OutOfOrder(&'static str),
}

/// Which limit of [`ReadLimits`](crate::ReadLimits) a file is beyond.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Limit {
    /// The bytes of the file.
    FileSize,
    /// The bytes of all parts, unpacked.
    UnpackedSize,
    /// How many times larger a part is unpacked than packed.
    Ratio,
    /// The number of parts.
    Parts,
    /// How deep elements are nested.
    Depth,
    /// The bytes of XML that are held at a time.
    Held,
}

impl Error {
    pub(crate) fn damaged(part: &str, reason: impl fmt::Display) -> Self {
        Self::Damaged {
            part: Some(part.to_owned()),
            reason: reason.to_string(),
        }
    }

    /// The error that a [`PackagePart`](crate::PackagePart) wrapped for [`io::Read`], or what else went wrong reading
    /// the part `part`.
    pub(crate) fn from_reading(part: &str, error: &io::Error) -> Self {
        match error.get_ref().and_then(|inner| inner.downcast_ref::<Self>()) {
            Some(own) => own.clone(),
            None => Self::damaged(part, error),
        }
    }
}

impl From<Error> for io::Error {
    fn from(error: Error) -> Self {
        Self::other(error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAPackage => f.write_str("the file is not an office package"),
            Self::Damaged { part: None, reason } => write!(f, "the package is damaged: {reason}"),
            Self::Damaged {
                part: Some(part),
                reason,
            } => write!(f, "the part {part} is damaged: {reason}"),
            Self::PasswordProtected => f.write_str("the file is protected with a password"),
            Self::TooLarge(limit) => write!(f, "the file is beyond a limit: {limit}"),
            Self::Stopped => f.write_str("reading was stopped"),
            Self::NoSuchPart(part) => write!(f, "the package has no part {part}"),
            Self::CannotWrite(reason) => write!(f, "this cannot be written: {reason}"),
            Self::OutOfOrder(what) => write!(f, "XML was used in the wrong order: {what}"),
        }
    }
}

impl std::error::Error for Error {}

impl fmt::Display for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::FileSize => "its size",
            Self::UnpackedSize => "its unpacked size",
            Self::Ratio => "how much it unpacks",
            Self::Parts => "its number of parts",
            Self::Depth => "how deep its elements are nested",
            Self::Held => "how much of it is held at a time",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_survives_its_way_through_a_reader() {
        let wrapped = io::Error::from(Error::Stopped);
        assert_eq!(Error::from_reading("a.xml", &wrapped), Error::Stopped);
        let other = io::Error::new(io::ErrorKind::InvalidInput, "corrupt deflate stream");
        assert_eq!(
            Error::from_reading("a.xml", &other),
            Error::damaged("a.xml", "corrupt deflate stream")
        );
    }

    #[test]
    fn an_error_says_what_is_wrong() {
        let said = [
            (Error::NotAPackage, "the file is not an office package"),
            (
                Error::Damaged {
                    part: None,
                    reason: "no directory".into(),
                },
                "the package is damaged: no directory",
            ),
            (Error::damaged("a.xml", "no end"), "the part a.xml is damaged: no end"),
            (Error::PasswordProtected, "the file is protected with a password"),
            (Error::TooLarge(Limit::FileSize), "the file is beyond a limit: its size"),
            (
                Error::TooLarge(Limit::UnpackedSize),
                "the file is beyond a limit: its unpacked size",
            ),
            (
                Error::TooLarge(Limit::Ratio),
                "the file is beyond a limit: how much it unpacks",
            ),
            (
                Error::TooLarge(Limit::Parts),
                "the file is beyond a limit: its number of parts",
            ),
            (
                Error::TooLarge(Limit::Depth),
                "the file is beyond a limit: how deep its elements are nested",
            ),
            (
                Error::TooLarge(Limit::Held),
                "the file is beyond a limit: how much of it is held at a time",
            ),
            (Error::Stopped, "reading was stopped"),
            (Error::NoSuchPart("a.xml".into()), "the package has no part a.xml"),
            (Error::CannotWrite("a bell".into()), "this cannot be written: a bell"),
            (Error::OutOfOrder("no end"), "XML was used in the wrong order: no end"),
        ];
        for (error, words) in said {
            assert_eq!(error.to_string(), words);
        }
    }
}

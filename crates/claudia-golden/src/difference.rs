//! What a comparison reports: the differences it found, or why it could not compare.

use std::fmt;

/// The first place where one part of two packages differs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    /// The part's name in the package, such as `word/document.xml`.
    pub part: String,
    /// Where in the part, as a path of the expected file's names (`/w:document/w:body[1]/w:p[3]`); empty for the
    /// whole part.
    pub at: String,
    /// What the expected file has there.
    pub expected: String,
    /// What the compared file has there instead.
    pub found: String,
}

impl Difference {
    pub(crate) fn new(part: &str, at: String, expected: String, found: String) -> Self {
        Self {
            part: part.to_owned(),
            at,
            expected,
            found,
        }
    }
}

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.part)?;
        if !self.at.is_empty() {
            write!(f, " at {}", self.at)?;
        }
        write!(f, ": expected {}, found {}", self.expected, self.found)
    }
}

/// Why two files could not be compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// One of the files is not a zip package; `side` is `expected` or `found`.
    NotAPackage {
        /// Which of the two files.
        side: &'static str,
        /// What the zip reader said.
        reason: String,
    },
    /// A part whose name says XML could not be read as XML; `side` is `expected` or `found`.
    NotXml {
        /// Which of the two files.
        side: &'static str,
        /// The part's name.
        part: String,
        /// What the XML reader said.
        reason: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAPackage { side, reason } => write!(f, "the {side} file is not a package: {reason}"),
            Self::NotXml { side, part, reason } => write!(f, "{part} of the {side} file is not XML: {reason}"),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_difference_says_the_part_the_place_and_both_sides() {
        let difference = Difference::new(
            "word/document.xml",
            "/w:document/w:body[1]".into(),
            "<w:p>".into(),
            "nothing".into(),
        );
        assert_eq!(
            difference.to_string(),
            "word/document.xml at /w:document/w:body[1]: expected <w:p>, found nothing"
        );
    }

    #[test]
    fn a_difference_of_the_whole_part_names_no_place() {
        let difference = Difference::new("mimetype", String::new(), "the part".into(), "no part".into());
        assert_eq!(difference.to_string(), "mimetype: expected the part, found no part");
    }

    #[test]
    fn an_error_says_which_file_and_why() {
        let error = Error::NotXml {
            side: "found",
            part: "content.xml".into(),
            reason: "unclosed".into(),
        };
        assert_eq!(error.to_string(), "content.xml of the found file is not XML: unclosed");
        let error = Error::NotAPackage {
            side: "expected",
            reason: "no end of directory".into(),
        };
        assert_eq!(
            error.to_string(),
            "the expected file is not a package: no end of directory"
        );
    }
}

//! Lengths on a page, as Word writes them.

use std::borrow::Cow;

use claudia_office_package::{XmlValue, length_in_mpt, number_in_mpt};

/// How many thousandths of a point a twentieth of one has.
const TWENTIETH: u32 = 50;

/// A length on a page as it is written: a number of twentieths of a point, or since 2010 a number with its unit, such as
/// `21cm`. It is kept as it stands there, also when it is no length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageLength(String);

impl PageLength {
    /// The length of `count` twentieths of a point.
    #[must_use]
    pub fn of_twentieths(count: i64) -> Self {
        Self(count.to_string())
    }

    /// How long it is, in thousandths of a point; `None` when it is no length.
    #[must_use]
    pub fn in_mpt(&self) -> Option<i64> {
        number_in_mpt(&self.0, TWENTIETH).or_else(|| length_in_mpt(&self.0))
    }
}

impl XmlValue for PageLength {
    fn from_xml(written: &str) -> Option<Self> {
        Some(Self(written.to_owned()))
    }

    fn to_xml(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.0)
    }
}

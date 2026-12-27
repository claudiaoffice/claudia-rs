//! XML by namespace: reading it one child after the other, and writing it.

mod name;
mod reader;
mod writer;

pub use name::{FilePosition, Namespace, PathStep, XmlName};
pub use reader::{OpenElement, XmlAttribute, XmlChild, XmlReader};
pub use writer::XmlWriter;

/// Whether `text` is only what XML calls white space.
pub(crate) fn is_blank(text: &str) -> bool {
    text.chars().all(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
}

/// Whether XML can hold the character `c`. It cannot hold most control characters, not even escaped.
#[must_use]
pub fn is_xml_character(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..)
}

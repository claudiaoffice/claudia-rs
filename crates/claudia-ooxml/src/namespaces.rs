//! The namespaces that several of the three formats use. Each has two forms: the transitional one, which nearly every
//! file has, and the strict one. Both are read, the transitional one is written.
//!
//! The words of one format alone are in the table of its own library.

use claudia_office_package::Namespace;

/// The content types of the parts.
pub const CONTENT_TYPES: Namespace = Namespace::new("", "http://schemas.openxmlformats.org/package/2006/content-types");
/// The parts that hold relationships.
pub const PACKAGE_RELATIONSHIPS: Namespace =
    Namespace::new("", "http://schemas.openxmlformats.org/package/2006/relationships");
/// The attributes that name a relationship by its id.
pub const R: Namespace = Namespace::new(
    "r",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
)
.also(&["http://purl.oclc.org/ooxml/officeDocument/relationships"]);
/// Alternate content, and what a program may ignore.
pub const MC: Namespace = Namespace::new("mc", "http://schemas.openxmlformats.org/markup-compatibility/2006");
/// Drawings and their text.
pub const A: Namespace = Namespace::new("a", "http://schemas.openxmlformats.org/drawingml/2006/main")
    .also(&["http://purl.oclc.org/ooxml/drawingml/main"]);
/// Formulas.
pub const M: Namespace = Namespace::new("m", "http://schemas.openxmlformats.org/officeDocument/2006/math")
    .also(&["http://purl.oclc.org/ooxml/officeDocument/math"]);
/// Drawings as programs before Office 2007 had them.
pub const V: Namespace = Namespace::new("v", "urn:schemas-microsoft-com:vml");

//! What docx, xlsx and pptx files share, and nothing that only one of them has.
//!
//! - [`OoxmlFile`] opens a file: its parts are found by following [`Relationship`]s from the package on, never by a
//!   fixed name. What nobody followed or read is given by [`OoxmlFile::unread`].
//! - [`OoxmlWriter`] writes one, with its relationships and [`ContentTypes`].
//! - [`AlternateContent`] is something that stands in a file once for each kind of program that may read it.
//! - [`namespaces`] is the table of the namespaces that several of the formats use, transitional and strict.
//!
//! Themes, document properties, drawings and charts will each be a module here, with the first story that needs them.
//! What a format does not declare until then is [`Unread`](claudia_office_package::Unread) in its place.

mod alternate_content;
mod content_types;
pub mod namespaces;
mod ooxml_file;
mod ooxml_writer;
mod relationships;
mod values;

pub use alternate_content::{AlternateContent, AlternateItem, Alternative, read_alternatives};
pub use content_types::{ContentTypes, DefaultContentType, PartContentType};
pub use ooxml_file::OoxmlFile;
pub use ooxml_writer::OoxmlWriter;
pub use relationships::{Relationship, RelationshipTarget, RelationshipType};
pub use values::OnOff;

//! What every office file is made of, whatever its format: a package (a zip) of parts, most of them XML.
//!
//! - [`Package`] opens a file within [`ReadLimits`], [`PackageWriter`] writes one with the same bytes every time.
//! - [`XmlReader`] and [`XmlWriter`] read and write a part by namespace, one element after the other.
//! - [`xml_type!`], [`xml_choice!`] and [`xml_value!`] declare what an element holds. The reader and the writer both
//!   come from the declaration, and whatever it does not name is kept as [`Unread`] where it was found.
//! - [`conservation`] checks that what was read and what is unread is together everything a part holds.
//!
//! [`length_in_mpt`] reads lengths such as `21cm`, as most formats write some.
//!
//! No format is known here: no name of an element, no relationship, no part a file must have.

pub mod conservation;
#[doc(hidden)]
pub mod declaration;
mod error;
mod length;
mod limits;
mod package;
mod package_writer;
mod unread;
mod xml;

pub use declaration::{StreamedXmlType, Streaming, XmlChoice, XmlType, XmlValue};
pub use error::{Error, Limit};
pub use length::{length_in_mpt, number_in_mpt};
pub use limits::{ReadLimits, StopSignal};
pub use package::{Package, PackagePart};
pub use package_writer::{PackagePartWriter, PackageWriter};
pub use unread::{Unread, UnreadKind};
pub use xml::{
    FilePosition, Namespace, OpenElement, PathStep, XmlAttribute, XmlChild, XmlName, XmlReader, XmlWriter,
    is_xml_character,
};

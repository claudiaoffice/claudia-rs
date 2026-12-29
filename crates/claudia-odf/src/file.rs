//! The package of an `OpenDocument` file, whichever kind of file it is.

mod error;
mod kind;
mod manifest;
mod odf_file;
mod odf_writer;
mod shown_in;

pub use error::OpenError;
pub use kind::OdfKind;
pub use manifest::{Encryption, Manifest, ManifestEntry};
pub use odf_file::{BesideTheContent, OdfFile};
pub(crate) use odf_file::{CONTENT, STYLES};
pub use odf_writer::OdfWriter;
pub(crate) use odf_writer::VERSION;
pub use shown_in::ShownInFrame;

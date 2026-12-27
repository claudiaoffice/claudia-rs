//! What every office file is made of, whatever its format: a package (a zip) of parts, most of them XML.
//!
//! - [`Package`] opens a file within [`ReadLimits`], [`PackageWriter`] writes one with the same bytes every time.
//!
//! No format is known here: no name of an element, no relationship, no part a file must have.

mod error;
mod limits;
mod package;
mod package_writer;

pub use error::{Error, Limit};
pub use limits::{ReadLimits, StopSignal};
pub use package::{Package, PackagePart};
pub use package_writer::{PackagePartWriter, PackageWriter};

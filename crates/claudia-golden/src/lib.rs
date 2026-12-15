//! The golden files of import and export (D3018): the corpus in `tests/golden/`, and the comparison of two office
//! files part by part.
//!
//! The corpus holds, for every file of the Python core's test-document library at commit 52af93e, the file itself
//! (`source.<ext>`) and what the Python core wrote for it (`export.<ext>`): the file imported and exported fresh. An
//! exporter of the Rust core passes a case when [`compare`] finds no difference between that export and its own.
//!
//! Two files are compared as packages: the same parts, each XML part the same tree after normalising (namespace
//! prefixes, the order of attributes, and the line breaks and indentation between elements do not count), every other
//! part the same bytes. The first difference of each part is reported, with the place it is at.

mod corpus;
mod difference;
mod package;
mod tree;
mod xml;

pub use corpus::{Case, cases, corpus_dir};
pub use difference::{Difference, Error};
pub use package::compare;

//! `OpenDocument` files (odt, ods, odp) as typed values. Texts are read and written; of tables and presentations what they
//! share with a text is here, and nothing that reads them.
//!
//! [`TextFile::open`] opens a text, whatever its name is, and [`TextFile::read_body`] hands out one paragraph or table after
//! the other. The values speak `OpenDocument`'s own words and say what the file says. These know what it means:
//!
//! - [`ShownWords`] says which words a person sees: which blanks count, and what tracked changes took out;
//! - [`inside`] finds the words in something this library does not know;
//! - [`StyleRules`] says whether something looks special, is hidden or begins a page;
//! - [`TextFile::shown_in`] says what a frame shows: a picture, a chart, a formula, a box with paragraphs.
//!
//! Whatever is not declared is [`Unread`](claudia_office_package::Unread) in the value it was found in, or in
//! [`TextFile::unread`] for whole parts. Nothing else is left out.
//!
//! [`write_text_file`] writes a new file.
//!
//! ```
//! use claudia_odf::{Block, NewPages, Paragraph, TextFile, write_text_file};
//! use claudia_office_package::ReadLimits;
//! use std::io::Cursor;
//!
//! let paragraph = Block::Paragraph(Paragraph::of_words("Dear Ben,"));
//! let bytes = write_text_file(Cursor::new(Vec::new()), [paragraph.clone()], &NewPages::default())?.into_inner();
//!
//! let file = TextFile::open(&bytes, ReadLimits::default())?;
//! let mut body = file.read_body()?;
//! assert_eq!(body.next_block()?, Some(paragraph));
//! assert_eq!(body.next_block()?, None);
//! body.finish()?;
//! file.styles()?;
//! assert!(file.unread().is_empty());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # What the three kinds of file share
//!
//! The package ([`OdfFile`], [`OdfWriter`]), the styles and the content ([`Paragraph`], [`Block`], [`Row`], [`Shape`]) know no
//! kind of file. Only [`TextFile`] and what reads and writes a text does.

mod content;
mod file;
mod namespaces;
mod styles;
mod text;

pub use content::*;
pub use file::*;
pub use namespaces::{DRAW, FO, LOEXT, MATH, NAMESPACES, OFFICE, STYLE, SVG, TABLE, TEXT};
pub use styles::*;
pub use text::*;

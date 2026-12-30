//! The exchange values that two apps share (`claudia-exchange`): a document as plain values, without ids, history or
//! branches, as an import makes it and an export takes it (D3241).
//!
//! The crate stands below the engines and depends on nothing: it knows no app, no file format and no kernel. Each engine
//! defines its own whole over these values, as composes does with `ExchangeText`, makes a document's creating step from
//! it and reads it from a branch.
//!
//! Now it holds [`ExchangeParagraph`], a paragraph of plain text, and [`PageSetup`], the page a document of any app is
//! printed on. A value joins it once a second app needs it:
//!
//! - **The look of words, lists and headings** become fields of [`ExchangeParagraph`], which then holds stretches of
//!   words that look alike instead of one text.
//! - **A table** becomes a value of its own that holds paragraphs in its cells, and **a picture** one that names its bytes
//!   by a handle, the bytes travelling beside the document. The whole of each engine says where they stand: between the
//!   paragraphs of a text, over the cells of a sheet, on a slide.
//! - **Lengths and colours** become types of their own here, each in one unit, so that no mapping hands a file
//!   format's units to an engine.
//!
//! Fields are private and each value is made by its constructor, which brings it into the one form it is kept in: so
//! that what an import made and an export reads back are equal.

mod page_setup;
mod paragraph;

pub use page_setup::{PageMargins, PageOrientation, PageRefusal, PageSetup};
pub use paragraph::ExchangeParagraph;

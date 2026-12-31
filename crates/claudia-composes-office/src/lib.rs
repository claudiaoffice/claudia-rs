//! Import and export of composes: files of other programs to and from an [`ExchangeText`], each way with a report of what
//! does not come along (D3242).
//!
//! [`read_text`] reads a whole file, and [`write_text`] writes one:
//!
//! ```
//! use claudia_composes_office::{WordFormat, read_text, write_text};
//! use claudia_office_package::{ReadLimits, StopSignal};
//! # use claudia_composes::ExchangeText;
//! # use claudia_exchange::ExchangeParagraph;
//! # let text = ExchangeText::new(vec![ExchangeParagraph::new("Dear Ben,")]);
//!
//! let file = write_text::<WordFormat>(text.clone(), StopSignal::never())?;
//! let imported = read_text::<WordFormat>(&file.bytes, ReadLimits::default())?;
//! assert_eq!(imported.text, text);
//! assert!(imported.report.is_empty());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! What both formats of texts need is in this folder: how paragraphs are put together, where the words of notes and text
//! boxes go, and how losses are counted (`TextDraft`), which page the text has (`PagesOfText`, `NumberLine`), and for which reasons
//! something may be left out (`LetGo`). What is
//! Word's is in `docx`, and what is `OpenDocument`'s in `odt`, each with the one table of what its names mean to a person.
//! Three things of Word's stand here too, as `LibreOffice` keeps them in its own files: its fields (`OpenFields`), the signs of
//! its fonts, and how words look (`WordsLook`).

#![warn(clippy::wildcard_enum_match_arm)]

mod claudias_page;
mod docx;
mod last_change;
mod let_go;
mod number_line;
mod odt;
mod open_fields;
mod pages_of_text;
mod signs;
mod text_draft;
mod whole_text;
mod words_look;

use claudia_composes::ExchangeText;
use claudia_office::{LossReport, OfficeFile, OfficeFormat, PieceReader, PieceWriter, ReadError, WriteError};
use claudia_office_package::{ReadLimits, StopSignal};

pub use docx::WordFormat;
pub use odt::OdtFormat;
pub use whole_text::{TextReader, TextWriter};

/// A text as a file gave it, and what of the file it does not hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedText {
    /// The text. A document can always be created with it.
    pub text: ExchangeText,
    /// What did not come along, or came along changed.
    pub report: LossReport,
}

/// Reads the whole file `bytes` of the format `F`. The same file gives the same text and report every time.
///
/// # Errors
///
/// Why it cannot be imported. A text that no document can be created with is [`ReadError::TooLarge`].
pub fn read_text<F: OfficeFormat<Piece = ExchangeText>>(
    bytes: &[u8],
    limits: ReadLimits,
) -> Result<ImportedText, ReadError> {
    let mut pieces = Vec::new();
    let report = F::read(bytes, limits)?.read_all(|text| pieces.push(text))?;
    let text = ExchangeText::joined(pieces);
    Ok(ImportedText { text, report })
}

/// Writes `text` into a new file of the format `F`.
///
/// # Errors
///
/// When `stop` says to stop, or the file cannot be written.
pub fn write_text<F: OfficeFormat<Piece = ExchangeText>>(
    text: ExchangeText,
    stop: StopSignal,
) -> Result<OfficeFile, WriteError> {
    let mut writer = F::write(stop)?;
    writer.write_piece(text)?;
    writer.finish()
}

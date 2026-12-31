//! `OpenDocument` texts.

mod blocks;
mod changes;
mod controls;
mod fields;
mod items;
mod meanings;
mod number_look;
mod page_lengths;
mod pages;
mod parts;
mod shapes;
mod tables;
mod unknown;
mod writing;

use claudia_composes::ExchangeText;
use claudia_office::{FileFormat, OfficeFormat, ReadError, WriteError};
use claudia_office_package::{ReadLimits, StopSignal};

use crate::{TextReader, TextWriter};

/// `OpenDocument` texts, `.odt`, and templates for them, `.ott`. What is written is always a text.
#[derive(Debug, Clone, Copy)]
pub struct OdtFormat;

impl OfficeFormat for OdtFormat {
    const FILE_FORMAT: FileFormat = FileFormat::Odt;
    type Piece = ExchangeText;
    type Reader<'f> = TextReader;
    type Writer = TextWriter;

    fn read(bytes: &[u8], limits: ReadLimits) -> Result<TextReader, ReadError> {
        let (text, report) = parts::read(bytes, limits)?;
        Ok(TextReader::new(text, report))
    }

    fn write(stop: StopSignal) -> Result<TextWriter, WriteError> {
        Ok(TextWriter::new(stop, writing::write))
    }
}

//! Word files.

mod blocks;
mod changes;
mod drawings;
mod fields;
mod meanings;
mod parts;
mod runs;
mod signs;
mod unknown;
mod writing;

use claudia_composes::ExchangeText;
use claudia_office::{FileFormat, OfficeFormat, ReadError, WriteError};
use claudia_office_package::{ReadLimits, StopSignal};

use crate::{TextReader, TextWriter};

/// Word files, `.docx`.
#[derive(Debug, Clone, Copy)]
pub struct WordFormat;

impl OfficeFormat for WordFormat {
    const FILE_FORMAT: FileFormat = FileFormat::Docx;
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

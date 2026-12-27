//! A text passes as one piece, in every format of texts.

use claudia_composes::ExchangeText;
use claudia_exchange::ExchangeParagraph;
use claudia_office::{LossReport, NextPiece, OfficeFile, PieceReader, PieceWriter, ReadError, WriteError};
use claudia_office_package::StopSignal;

/// Hands out the text of a file as its one piece, and then the report.
#[derive(Debug)]
pub struct TextReader {
    /// `None` once it was handed out.
    text: Option<ExchangeText>,
    report: LossReport,
}

impl TextReader {
    pub(crate) fn new(text: ExchangeText, report: LossReport) -> Self {
        let text = Some(text);
        Self { text, report }
    }
}

impl PieceReader for TextReader {
    type Piece = ExchangeText;

    fn next_piece(mut self) -> Result<NextPiece<Self>, ReadError> {
        Ok(match self.text.take() {
            Some(text) => NextPiece::Piece(text, self),
            None => NextPiece::End(self.report),
        })
    }
}

/// Writes a whole file with the paragraphs of a text.
type WriteFile = fn(&[ExchangeParagraph], &StopSignal) -> Result<OfficeFile, WriteError>;

/// Writes a text, its one piece, into a file. The paragraphs of several would follow each other.
#[derive(Debug)]
pub struct TextWriter {
    paragraphs: Vec<ExchangeParagraph>,
    stop: StopSignal,
    write_file: WriteFile,
}

impl TextWriter {
    pub(crate) fn new(stop: StopSignal, write_file: WriteFile) -> Self {
        Self {
            paragraphs: Vec::new(),
            stop,
            write_file,
        }
    }
}

impl PieceWriter for TextWriter {
    type Piece = ExchangeText;

    fn write_piece(&mut self, text: ExchangeText) -> Result<(), WriteError> {
        self.paragraphs.extend_from_slice(text.paragraphs());
        Ok(())
    }

    fn finish(self) -> Result<OfficeFile, WriteError> {
        (self.write_file)(&self.paragraphs, &self.stop)
    }
}

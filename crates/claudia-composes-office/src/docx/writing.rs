//! A text into a new Word file.

use std::cell::Cell;
use std::io::Cursor;

use claudia_docx::{Block, Paragraph, write_word_file};
use claudia_exchange::ExchangeParagraph;
use claudia_office::{LossReport, OfficeFile, WriteError};
use claudia_office_package::StopSignal;

/// Writes `paragraphs`. Nothing of them is lost: a Word file holds every character that an [`ExchangeParagraph`] can have,
/// which has no control characters but the tab and the end of a line.
pub(super) fn write(paragraphs: &[ExchangeParagraph], stop: &StopSignal) -> Result<OfficeFile, WriteError> {
    let stopped = Cell::new(false);
    let goes_on = |_: &&ExchangeParagraph| {
        stopped.set(stop.check().is_err());
        !stopped.get()
    };
    let blocks = paragraphs
        .iter()
        .take_while(goes_on)
        .map(|paragraph| Block::Paragraph(Paragraph::of_words(paragraph.text())));
    let file = write_word_file(Cursor::new(Vec::new()), blocks)?;
    if stopped.get() {
        return Err(WriteError::Stopped);
    }
    Ok(OfficeFile {
        bytes: file.into_inner(),
        report: LossReport::default(),
    })
}

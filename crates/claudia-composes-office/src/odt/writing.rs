//! A text into a new `OpenDocument` text.

use std::io::Cursor;

use claudia_exchange::ExchangeParagraph;
use claudia_odf::{Block, Paragraph, write_text_file};
use claudia_office::{OfficeFile, WriteError};
use claudia_office_package::StopSignal;

use crate::whole_text::write_blocks;

pub(super) fn write(paragraphs: &[ExchangeParagraph], stop: &StopSignal) -> Result<OfficeFile, WriteError> {
    let block = |words: &str| Block::Paragraph(Paragraph::of_words(words));
    write_blocks(paragraphs, stop, block, |blocks| {
        write_text_file(Cursor::new(Vec::new()), blocks)
    })
}

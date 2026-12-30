//! A text into a new Word file.

use std::io::Cursor;

use claudia_docx::{Block, Paragraph, write_word_file};
use claudia_exchange::ExchangeParagraph;
use claudia_office::{OfficeFile, WriteError};
use claudia_office_package::StopSignal;

use crate::whole_text::write_blocks;

pub(super) fn write(paragraphs: &[ExchangeParagraph], stop: &StopSignal) -> Result<OfficeFile, WriteError> {
    let block = |words: &str| Block::Paragraph(Paragraph::of_words(words));
    write_blocks(paragraphs, stop, block, |blocks| {
        write_word_file(Cursor::new(Vec::new()), blocks)
    })
}

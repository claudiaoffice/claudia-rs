//! A text into a new Word file.

use std::io::Cursor;

use claudia_composes::ExchangeText;
use claudia_docx::{
    Alignment, Block, NamedValue, NewPages, PageLength, PageMargins, PageSize, PaperOrientation, Paragraph,
    ParagraphAlignment, ParagraphItem, ParagraphProperties, Run, RunItem, RunProperties, Text, complex_field,
    write_word_file,
};
use claudia_exchange::{PageOrientation, PageSetup};
use claudia_office::{OfficeFile, WriteError};
use claudia_office_package::StopSignal;

use crate::claudias_page::{BETWEEN, NUMBER_COLOR, NUMBER_SIZE, as_it_lies, below_number};
use crate::whole_text::write_blocks;

pub(super) fn write(text: &ExchangeText, stop: &StopSignal) -> Result<OfficeFile, WriteError> {
    let block = |words: &str| Block::Paragraph(Paragraph::of_words(words));
    let pages = pages(&text.page());
    write_blocks(text, stop, block, |blocks| {
        write_word_file(Cursor::new(Vec::new()), blocks, pages)
    })
}

/// `page` in Word's words. All of it is said, as programs differ in what they take for a page nobody chose.
fn pages(page: &PageSetup) -> NewPages {
    let (width, height) = as_it_lies(page);
    let is_wide = page.orientation() == PageOrientation::Landscape;
    let margins = page.margins();
    NewPages {
        size: Some(PageSize {
            width: Some(length(width)),
            height: Some(length(height)),
            orientation: is_wide.then_some(PaperOrientation::Landscape),
            ..PageSize::default()
        }),
        margins: Some(PageMargins {
            top: Some(length(margins.top)),
            right: Some(length(margins.right)),
            bottom: Some(length(margins.bottom)),
            left: Some(length(margins.left)),
            header: Some(length(0)),
            footer: Some(length(below_number(margins))),
            gutter: Some(length(0)),
            ..PageMargins::default()
        }),
        footer: if page.has_page_numbers() {
            vec![Block::Paragraph(page_number())]
        } else {
            Vec::new()
        },
    }
}

/// Word counts in twentieths of a point.
fn length(mpt: u32) -> PageLength {
    PageLength::of_twentieths(i64::from(mpt + 25) / 50)
}

/// How a page number looks.
pub(super) fn look_of_number() -> RunProperties {
    let value = |value: String| NamedValue {
        value: Some(value),
        ..NamedValue::default()
    };
    RunProperties {
        color: Some(value(NUMBER_COLOR.to_owned())),
        // In halves of a point.
        size: Some(value((NUMBER_SIZE * 2).to_string())),
        ..RunProperties::default()
    }
}

/// "1 / 3", which each program counts for itself.
fn page_number() -> Paragraph {
    let look = look_of_number();
    let between = ParagraphItem::Run(Run {
        properties: Some(Box::new(look.clone())),
        items: vec![RunItem::Text(Text::of_words(BETWEEN))],
        ..Run::default()
    });
    let mut items = complex_field("PAGE", "1", &look);
    items.push(between);
    items.extend(complex_field("NUMPAGES", "1", &look));
    Paragraph {
        properties: Some(Box::new(ParagraphProperties {
            alignment: Some(ParagraphAlignment {
                value: Some(Alignment::Center),
                ..ParagraphAlignment::default()
            }),
            ..ParagraphProperties::default()
        })),
        items,
        ..Paragraph::default()
    }
}

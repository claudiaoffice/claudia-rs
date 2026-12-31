//! A text into a new `OpenDocument` text.

use std::io::Cursor;

use claudia_composes::ExchangeText;
use claudia_exchange::{PageOrientation, PageSetup};
use claudia_odf::{
    Block, Field, FieldWords, HeaderFooterProperties, NewFooter, NewPages, NewParagraphStyle, PageLayoutProperties,
    Paragraph, ParagraphItem, write_text_file,
};
use claudia_office::{OfficeFile, WriteError};
use claudia_office_package::StopSignal;

use crate::claudias_page::{BETWEEN, NUMBER_COLOR, NUMBER_LINE, NUMBER_SIZE, as_it_lies, below_number};
use crate::whole_text::write_blocks;

/// The style of the paragraph with the page number.
const NUMBER_STYLE: &str = "PageNumber";

pub(super) fn write(text: &ExchangeText, stop: &StopSignal) -> Result<OfficeFile, WriteError> {
    let block = |words: &str| Block::Paragraph(Paragraph::of_words(words));
    let pages = pages(&text.page());
    write_blocks(text, stop, block, |blocks| {
        write_text_file(Cursor::new(Vec::new()), blocks, &pages)
    })
}

/// `page` in the words of `OpenDocument`. All of it is said, as programs differ in what they take for a page nobody chose. A footer
/// stands above the margin there, so with page numbers the room below the text is parted in two.
fn pages(page: &PageSetup) -> NewPages {
    let (width, height) = as_it_lies(page);
    let margins = page.margins();
    let orientation = match page.orientation() {
        PageOrientation::Portrait => "portrait",
        PageOrientation::Landscape => "landscape",
    };
    let below_footer = if page.has_page_numbers() {
        below_number(margins)
    } else {
        margins.bottom
    };
    NewPages {
        layout: Some(PageLayoutProperties {
            orientation: Some(orientation.to_owned()),
            width: Some(length(width)),
            height: Some(length(height)),
            margin_top: Some(length(margins.top)),
            margin_right: Some(length(margins.right)),
            margin_bottom: Some(length(below_footer)),
            margin_left: Some(length(margins.left)),
            number_format: Some("1".to_owned()),
            ..PageLayoutProperties::default()
        }),
        footer: page.has_page_numbers().then(|| footer(margins.bottom - below_footer)),
    }
}

/// `mpt` in points, to the thousandth.
fn length(mpt: u32) -> String {
    format!("{}.{:03}pt", mpt / 1000, mpt % 1000)
}

/// "1 / 3" in a footer of this height, which each program counts for itself. `LibreOffice` takes the room above the line for a part
/// of the height.
fn footer(height: u32) -> NewFooter {
    let count = |field: fn(FieldWords) -> Field| {
        ParagraphItem::Field(field(FieldWords {
            words: Some("1".to_owned()),
            ..FieldWords::default()
        }))
    };
    let mut items = vec![count(Field::PageNumber)];
    items.extend(Paragraph::of_words(BETWEEN).items);
    items.push(count(Field::PageCount));
    NewFooter {
        room: HeaderFooterProperties {
            min_height: Some(length(height)),
            margin_top: Some(length(height.saturating_sub(NUMBER_LINE))),
            ..HeaderFooterProperties::default()
        },
        items: vec![Block::Paragraph(Paragraph {
            style: Some(NUMBER_STYLE.to_owned()),
            items,
            ..Paragraph::default()
        })],
        look: NewParagraphStyle {
            name: NUMBER_STYLE.to_owned(),
            text_align: "center".to_owned(),
            font_size: format!("{NUMBER_SIZE}pt"),
            color: format!("#{NUMBER_COLOR}"),
        },
    }
}

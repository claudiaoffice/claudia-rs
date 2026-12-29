//! What odt, ods and odp share, tried on a sheet and on a slide. The types for these two are declared here, from the shared
//! ones: this library has no reader for tables and presentations yet.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

use std::io::{BufReader, Read};
use std::path::Path;

use claudia_odf::{
    Block, FrameItem, NAMESPACES, OdfFile, OdfKind, Paragraph, Row, RowItem, RowVisibility, Shape, Shown, ShownInFrame,
    ShownWords, TableColumn,
};
use claudia_office_package::conservation;
use claudia_office_package::{Namespace, ReadLimits, Streaming, XmlReader, xml_choice, xml_type};

const OFFICE: Namespace = Namespace::new("office", "urn:oasis:names:tc:opendocument:xmlns:office:1.0");
const TABLE: Namespace = Namespace::new("table", "urn:oasis:names:tc:opendocument:xmlns:table:1.0");
const DRAW: Namespace = Namespace::new("draw", "urn:oasis:names:tc:opendocument:xmlns:drawing:1.0");
const CONTENT: (&Namespace, &str) = (&OFFICE, "document-content");
/// How many rows a sheet has.
const ROWS: u32 = 1_048_576;

xml_type! {
    /// The part with the content.
    pub struct Content {} streams ContentItem {}
}
xml_choice! {
    /// What it holds.
    pub enum ContentItem {
        /// The content.
        streamed Body(ContentBody) = OFFICE "body",
    }
}
xml_type! {
    /// The content.
    pub struct ContentBody {} streams BodyItem {}
}
xml_choice! {
    /// What it is.
    pub enum BodyItem {
        /// Sheets.
        streamed Sheets(Sheets) = OFFICE "spreadsheet",
        /// Slides.
        streamed Slides(Slides) = OFFICE "presentation",
    }
}
xml_type! {
    /// All sheets.
    pub struct Sheets {} streams SheetsItem {}
}
xml_choice! {
    /// What a table is made of.
    pub enum SheetsItem {
        /// A sheet.
        streamed Sheet(Sheet) = TABLE "table",
    }
}
xml_type! {
    /// A sheet of any length.
    pub struct Sheet {
        /// Its name.
        attribute name: String = TABLE "name",
        /// Its columns.
        children columns: TableColumn = TABLE "table-column",
    } streams SheetItem {}
}
xml_choice! {
    /// What a sheet holds without end.
    pub enum SheetItem {
        /// A row.
        element Row(Row) = TABLE "table-row",
    }
}
xml_type! {
    /// All slides.
    pub struct Slides {} streams SlidesItem {}
}
xml_choice! {
    /// What a presentation is made of.
    pub enum SlidesItem {
        /// A slide.
        element Slide(Slide) = DRAW "page",
    }
}
xml_type! {
    /// A slide.
    pub struct Slide {
        /// Its drawings, from the one at the back on.
        ordered items: SlideItem,
    }
}
xml_choice! {
    /// What a slide is made of.
    pub enum SlideItem {
        /// A drawing.
        any Shape(Shape),
    }
}

fn office_file(name: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/office/odt");
    std::fs::read(folder.join(name)).unwrap()
}

/// The words of a paragraph that has nothing but words.
fn words(paragraph: &Paragraph) -> String {
    let mut shown = ShownWords::default();
    shown.begin_paragraph(paragraph);
    let words = paragraph.items.iter().map(|item| match shown.of(item) {
        Shown::Words(words) => words.into_owned(),
        other => panic!("{other:?}"),
    });
    words.collect()
}

/// What is given of each row: its first words, and how many rows it stands for.
type SeenRow = (Option<String>, u32);

/// Goes through the sheets that `xml` reads, holding one row at a time.
fn rows(xml: &mut XmlReader<'_>, mut see: impl FnMut(SeenRow)) {
    let mut content: Streaming<Content> = xml.stream_root(CONTENT.0, CONTENT.1).unwrap();
    while let Some(item) = content.next(xml).unwrap() {
        let ContentItem::Body(mut body) = item else { continue };
        while let Some(item) = body.next(xml).unwrap() {
            let BodyItem::Sheets(mut sheets) = item else {
                panic!("no sheets")
            };
            while let Some(SheetsItem::Sheet(mut sheet)) = sheets.next(xml).unwrap() {
                while let Some(item) = sheet.next(xml).unwrap() {
                    let SheetItem::Row(row) = item else { panic!("no row") };
                    see((first_words(&row), row.times()));
                }
            }
        }
    }
}

fn first_words(row: &Row) -> Option<String> {
    let RowItem::Cell(cell) = row.items.first()? else {
        return None;
    };
    match cell.items.first()? {
        Block::Paragraph(paragraph) => Some(words(paragraph)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_paragraph_in_a_cell_of_a_sheet_is_the_one_of_a_text() {
    let bytes = office_file("table.ods");
    let file = OdfFile::open(&bytes, ReadLimits::default()).unwrap();
    assert_eq!(file.kind(), OdfKind::Spreadsheet);
    let mut xml = XmlReader::new(file.part("content.xml").unwrap());
    let mut seen = Vec::new();
    rows(&mut xml, |row| seen.push(row));
    assert_eq!(seen, [(Some("Bread".to_owned()), 1)]);
}

#[test]
fn a_paragraph_in_a_shape_on_a_slide_is_the_one_of_a_text() {
    let bytes = office_file("presentation.odp");
    let file = OdfFile::open(&bytes, ReadLimits::default()).unwrap();
    assert_eq!(file.kind(), OdfKind::Presentation);
    let mut xml = XmlReader::new(file.part("content.xml").unwrap());
    let mut content: Streaming<Content> = xml.stream_root(CONTENT.0, CONTENT.1).unwrap();
    // A slide says how it is laid out before the content.
    let mut body = loop {
        match content.next(&mut xml).unwrap() {
            Some(ContentItem::Body(body)) => break body,
            Some(ContentItem::Unread(_)) => {}
            None => panic!("no content"),
        }
    };
    let Some(BodyItem::Slides(mut slides)) = body.next(&mut xml).unwrap() else {
        panic!("no slides")
    };
    let Some(SlidesItem::Slide(slide)) = slides.next(&mut xml).unwrap() else {
        panic!("no slide")
    };
    let [SlideItem::Shape(Shape::Frame(frame))] = slide.items.as_slice() else {
        panic!("{slide:?}")
    };
    assert!(matches!(frame.items.as_slice(), [FrameItem::TextBox(_)]));
    let ShownInFrame::TextBox(text) = file.shown_in(frame).unwrap() else {
        panic!("no text box")
    };
    let [Block::Paragraph(paragraph)] = text.items.as_slice() else {
        panic!("{text:?}")
    };
    assert_eq!(words(paragraph), "Meet me at noon");
}

#[test]
fn nothing_is_lost_of_a_sheet_or_a_slide() {
    for name in ["table.ods", "presentation.odp"] {
        let bytes = office_file(name);
        let file = OdfFile::open(&bytes, ReadLimits::default()).unwrap();
        let mut content = Vec::new();
        file.part("content.xml").unwrap().read_to_end(&mut content).unwrap();
        let lost = conservation::check_streamed::<Content>(&content, CONTENT, NAMESPACES).unwrap();
        assert!(lost.is_empty(), "{name}: {lost:?}");
    }
}

/// A sheet whose rows are made while they are read: `before`, then `unit` so many times, then the end.
fn long_sheet(unit: &'static str, times: usize) -> impl Read {
    let declared = "xmlns:office='urn:oasis:names:tc:opendocument:xmlns:office:1.0' \
        xmlns:table='urn:oasis:names:tc:opendocument:xmlns:table:1.0' \
        xmlns:text='urn:oasis:names:tc:opendocument:xmlns:text:1.0'";
    let before = format!(
        "<office:document-content {declared}><office:body><office:spreadsheet><table:table table:name='One'>\
         <table:table-column table:number-columns-repeated='16384'/>"
    );
    let after = "</table:table></office:spreadsheet></office:body></office:document-content>";
    let mut left = times;
    let units = std::iter::from_fn(move || {
        left = left.checked_sub(1)?;
        Some(unit)
    });
    let units = Units { units, at_hand: b"" };
    std::io::Cursor::new(before.into_bytes())
        .chain(units)
        .chain(after.as_bytes())
}

struct Units<I> {
    units: I,
    at_hand: &'static [u8],
}

impl<I: Iterator<Item = &'static str>> Read for Units<I> {
    fn read(&mut self, target: &mut [u8]) -> std::io::Result<usize> {
        if self.at_hand.is_empty() {
            self.at_hand = self.units.next().unwrap_or_default().as_bytes();
        }
        self.at_hand.read(target)
    }
}

const FEW: u64 = 1 << 12;

#[test]
fn a_row_that_stands_for_a_million_is_one_row() {
    let row = "<table:table-row table:number-rows-repeated='1048576' table:visibility='collapse'>\
               <table:table-cell table:number-columns-repeated='16384'/></table:table-row>";
    let limits = ReadLimits {
        held: FEW,
        ..ReadLimits::default()
    };
    let mut xml = XmlReader::from_source(BufReader::new(long_sheet(row, 1)), "content.xml", &limits);
    let mut seen = Vec::new();
    rows(&mut xml, |row| seen.push(row));
    xml.finish().unwrap();
    assert_eq!(seen, [(None, ROWS)]);
}

/// Must not break: E18.10. The key risk of one library for three kinds of file: a sheet with very many rows does not fit it.
#[test]
fn must_not_break_very_many_rows_are_gone_through_with_one_in_memory() {
    let row = "<table:table-row><table:table-cell><text:p>Bread</text:p></table:table-cell></table:table-row>";
    let count = 100_000;
    // The limit is what a few rows weigh. Were they kept, the second hundred would be refused.
    let limits = ReadLimits {
        held: FEW,
        ..ReadLimits::default()
    };
    let mut xml = XmlReader::from_source(BufReader::new(long_sheet(row, count)), "content.xml", &limits);
    let mut seen = 0;
    rows(&mut xml, |(words, times)| {
        assert_eq!((words.as_deref(), times), (Some("Bread"), 1));
        seen += 1;
    });
    xml.finish().unwrap();
    assert_eq!(seen, count);
}

#[test]
fn a_row_and_a_cell_say_how_many_they_stand_for() {
    let row = Row::default();
    assert_eq!(row.times(), 1);
    assert_eq!(
        Row {
            repeated: Some(0),
            ..Row::default()
        }
        .times(),
        1
    );
    assert_eq!(
        Row {
            repeated: Some(7),
            visibility: Some(RowVisibility::Filtered),
            ..Row::default()
        }
        .times(),
        7
    );
    assert_eq!(
        claudia_odf::Cell {
            repeated: Some(3),
            ..Default::default()
        }
        .times(),
        3
    );
    assert_eq!(claudia_odf::Cell::default().times(), 1);
}

/// What the three kinds share must not lean on what only a text has.
#[test]
fn the_shared_modules_know_nothing_of_the_one_for_texts() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut looked_at = 0;
    for module in ["content", "file", "styles"] {
        for entry in std::fs::read_dir(source.join(module)).unwrap() {
            let path = entry.unwrap().path();
            let code = std::fs::read_to_string(&path).unwrap();
            assert!(!code.contains("use crate::text"), "{}", path.display());
            looked_at += 1;
        }
    }
    assert!(looked_at > 15, "{looked_at}");
}

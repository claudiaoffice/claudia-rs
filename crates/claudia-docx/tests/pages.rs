//! How the pages of a Word file are: what a file says of them, and what a new one does.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

use std::io::{Cursor, Write};

use claudia_docx::{
    Block, BodyEnd, NamedValue, NewPages, PageLength, PageMargins, PageSize, PaperOrientation, Paragraph,
    ParagraphItem, RunProperties, SectionProperties, Settings, Toggle, W, WordFile, WordPart, complex_field,
    write_word_file,
};
use claudia_office_package::{Package, ReadLimits, XmlReader, XmlType};
use claudia_ooxml::{OoxmlWriter, RelationshipType};

fn read<T: XmlType>(root: &str, inside: &str) -> T {
    let xml =
        format!("<w:{root} xmlns:w='http://schemas.openxmlformats.org/wordprocessingml/2006/main'>{inside}</w:{root}>");
    XmlReader::from_bytes(xml.as_bytes(), "a.xml", &ReadLimits::default())
        .read_root(&W, root)
        .unwrap()
}

fn length(twentieths: i64) -> PageLength {
    PageLength::of_twentieths(twentieths)
}

fn landscape() -> NewPages {
    NewPages {
        size: Some(PageSize {
            width: Some(length(16838)),
            height: Some(length(11906)),
            orientation: Some(PaperOrientation::Landscape),
            ..PageSize::default()
        }),
        margins: Some(PageMargins {
            top: Some(length(1417)),
            right: Some(length(1418)),
            bottom: Some(length(1419)),
            left: Some(length(1420)),
            header: Some(length(0)),
            footer: Some(length(600)),
            gutter: Some(length(0)),
            ..PageMargins::default()
        }),
        footer: Vec::new(),
    }
}

/// The footer "1 / 3", small.
fn numbered() -> Paragraph {
    let look = RunProperties {
        size: Some(NamedValue {
            value: Some("18".to_owned()),
            ..NamedValue::default()
        }),
        ..RunProperties::default()
    };
    let mut items = complex_field("PAGE", "1", &look);
    items.extend(Paragraph::of_words(" / ").items);
    items.extend(complex_field("NUMPAGES", "3", &look));
    Paragraph {
        items,
        ..Paragraph::default()
    }
}

fn written(pages: NewPages) -> Vec<u8> {
    let letter = [Block::Paragraph(Paragraph::of_words("Dear Ben,"))];
    write_word_file(Cursor::new(Vec::new()), letter, pages)
        .unwrap()
        .into_inner()
}

fn end_of(file: &WordFile<'_>) -> BodyEnd {
    let Some(WordPart::Body(part)) = file.parts().into_iter().next() else {
        panic!("a text comes first")
    };
    let mut body = part.read().unwrap();
    while body.next_block().unwrap().is_some() {}
    body.finish().unwrap()
}

#[test]
fn a_length_is_a_number_or_has_a_unit() {
    let size: PageSize = read("pgSz", "");
    assert_eq!(size.width, None);
    let width = |written: &str| {
        let section: SectionProperties = read("sectPr", &format!("<w:pgSz w:w='{written}'/>"));
        section.page.unwrap().width.unwrap().in_mpt()
    };
    assert_eq!(width("11906"), Some(595_300));
    assert_eq!(width("-20"), Some(-1_000));
    assert_eq!(width("21cm"), Some(595_276));
    assert_eq!(width("a lot"), None);
}

#[test]
fn a_new_file_has_the_pages_it_was_given() {
    let bytes = written(landscape());
    let file = WordFile::open(&bytes, ReadLimits::default()).unwrap();
    let [section] = &end_of(&file).sections[..] else {
        panic!("one section")
    };
    assert_eq!(
        (&section.page, &section.margins),
        (&landscape().size, &landscape().margins)
    );
    assert_eq!(section.footers, []);
    assert_eq!(file.parts().len(), 1, "no footer");
    assert_eq!(file.unread(), []);
}

#[test]
fn each_thing_that_is_said_of_the_pages_alone_is_in_the_file() {
    let size = NewPages {
        margins: None,
        ..landscape()
    };
    let margins = NewPages {
        size: None,
        ..landscape()
    };
    for pages in [size, margins] {
        let bytes = written(pages.clone());
        let file = WordFile::open(&bytes, ReadLimits::default()).unwrap();
        let section = end_of(&file).sections.remove(0);
        assert_eq!((section.page, section.margins), (pages.size, pages.margins));
        let raw = Package::open(&bytes, ReadLimits::default())
            .unwrap()
            .read_part("word/document.xml")
            .unwrap();
        let raw = String::from_utf8(raw).unwrap();
        assert!(
            !raw.contains("xmlns:r="),
            "without a footer it names no other part: {raw}"
        );
    }
}

#[test]
fn the_settings_are_read_from_the_file() {
    let mut writer = OoxmlWriter::new(Cursor::new(Vec::new()));
    let main = "word/document.xml";
    let parts = [
        (main, "document", "<w:body/>"),
        ("word/settings.xml", "settings", "<w:mirrorMargins/>"),
    ];
    for (name, root, inside) in parts {
        let mut part = writer.start_part(name, "application/xml").unwrap();
        let w = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
        write!(part, "<w:{root} xmlns:w='{w}'>{inside}</w:{root}>").unwrap();
    }
    writer.relate("", RelationshipType::MAIN_PART, main);
    writer.relate(main, RelationshipType::office("settings"), "word/settings.xml");
    let bytes = writer.finish().unwrap().into_inner();
    let file = WordFile::open(&bytes, ReadLimits::default()).unwrap();
    assert!(file.settings().unwrap().has_mirrored_margins.is_some());
}

#[test]
fn a_new_file_that_says_nothing_of_its_pages_has_no_section() {
    let bytes = written(NewPages::default());
    let file = WordFile::open(&bytes, ReadLimits::default()).unwrap();
    assert_eq!(end_of(&file).sections, []);
}

/// Programs count the pages themselves, so the numbers are fields.
#[test]
fn a_new_file_has_its_footer_on_every_page() {
    let footer = Block::Paragraph(numbered());
    let pages = NewPages {
        footer: vec![footer.clone()],
        ..NewPages::default()
    };
    let bytes = written(pages.clone());
    assert_eq!(bytes, written(pages), "the same bytes every time");
    let file = WordFile::open(&bytes, ReadLimits::default()).unwrap();
    let end = end_of(&file);
    let [named] = &end.sections[0].footers[..] else {
        panic!("one footer")
    };
    assert_eq!(named.pages.as_deref(), Some("default"));
    let led_to = file.follow_id("word/document.xml", named.relationship.as_deref().unwrap());
    let parts = file.parts();
    let Some(WordPart::Footer(part)) = parts.last() else {
        panic!("{parts:?}")
    };
    assert_eq!(led_to.unwrap().target.part(), Some(part.name()));
    let mut items = part.read().unwrap();
    assert_eq!(items.next_item().unwrap(), Some(footer));
    assert_eq!(items.next_item().unwrap(), None);
    items.finish().unwrap();
    let raw = Package::open(&bytes, ReadLimits::default())
        .unwrap()
        .read_part("word/footer1.xml")
        .unwrap();
    let raw = String::from_utf8(raw).unwrap();
    assert_eq!(
        raw.matches("<w:sz w:val=\"18\"/>").count(),
        10,
        "each piece of a field has its look: {raw}"
    );
    for kind in ["begin", "separate", "end"] {
        assert_eq!(
            raw.matches(&format!("w:fldCharType=\"{kind}\"")).count(),
            2,
            "{kind}: {raw}"
        );
    }
    assert!(
        raw.contains("> PAGE </w:instrText>") && raw.contains("> NUMPAGES </w:instrText>"),
        "{raw}"
    );
}

#[test]
fn a_field_has_its_code_and_its_result() {
    let field = Paragraph {
        items: complex_field("PAGE", "7", &RunProperties::default()),
        ..Paragraph::default()
    };
    assert_eq!(field.items.len(), 5);
    let mut words = claudia_docx::ShownWords::default();
    let mut shown = String::new();
    for item in &field.items {
        let ParagraphItem::Run(run) = item else { panic!("a run") };
        if let claudia_docx::Shown::Words(said) = words.of(&run.items[0]) {
            shown.push_str(&said);
        }
    }
    assert_eq!(shown, "7");
}

#[test]
fn a_section_says_how_its_pages_are_counted_and_whether_the_first_is_another() {
    let section: SectionProperties = read("sectPr", "<w:pgNumType w:fmt='lowerRoman' w:start='3'/><w:titlePg/>");
    let numbering = section.numbering.unwrap();
    assert_eq!(
        (numbering.format.as_deref(), numbering.start.as_deref()),
        (Some("lowerRoman"), Some("3"))
    );
    assert!(section.has_first_page.as_ref().is_some_and(Toggle::is_on));
}

#[test]
fn the_settings_say_whether_left_and_right_pages_differ() {
    let settings: Settings = read(
        "settings",
        "<w:zoom w:percent='100'/><w:mirrorMargins/><w:printTwoOnOne w:val='0'/><w:evenAndOddHeaders/><w:bookFoldPrinting/>",
    );
    let is_on = |toggle: &Option<Toggle>| toggle.as_ref().map(Toggle::is_on);
    assert_eq!(
        [
            is_on(&settings.has_mirrored_margins),
            is_on(&settings.has_two_on_one),
            is_on(&settings.has_even_pages),
            is_on(&settings.is_booklet),
            is_on(&settings.is_booklet_from_right),
        ],
        [Some(true), Some(false), Some(true), Some(true), None]
    );
    assert_eq!(settings.unread.len(), 1, "the rest is nobody's here");
    let bytes = written(NewPages::default());
    let file = WordFile::open(&bytes, ReadLimits::default()).unwrap();
    assert_eq!(file.settings().unwrap(), Settings::default(), "a file without any");
}

/// A colour and a size are a look, as any other property is.
#[test]
fn a_colour_and_a_size_are_a_look() {
    let has_look = |properties: &str| read::<RunProperties>("rPr", properties).has_look();
    assert!(has_look("<w:color w:val='FF0000'/>"));
    assert!(has_look("<w:color w:val='auto' w:themeColor='accent1'/>"));
    assert!(!has_look("<w:color w:val='auto'/>"));
    assert!(has_look("<w:sz w:val='18'/>"));
}

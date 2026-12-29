//! Files that no program should write, and that are read all the same, with nothing lost.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

mod reading;

use std::io::Cursor;

use claudia_odf::{Block, OdfFile, OpenError, ParagraphItem, Shape, ShownInFrame, TextFile};
use claudia_office_package::{Error, PackageWriter, ReadLimits, StopSignal};

const TEXT: &str = "application/vnd.oasis.opendocument.text";

fn package(parts: &[(&str, &str)]) -> Vec<u8> {
    let mut package = PackageWriter::new(Cursor::new(Vec::new()));
    for (name, content) in parts {
        package.add_stored(name, content.as_bytes()).unwrap();
    }
    package.finish().unwrap().into_inner()
}

/// A file whose content has `inside` as the children of its root.
fn file(inside: &str) -> Vec<u8> {
    let content = format!(
        "<office:document-content xmlns:office='urn:oasis:names:tc:opendocument:xmlns:office:1.0' \
         xmlns:text='urn:oasis:names:tc:opendocument:xmlns:text:1.0' xmlns:form='urn:oasis:names:tc:opendocument:xmlns:form:1.0' \
         xmlns:table='urn:oasis:names:tc:opendocument:xmlns:table:1.0' xmlns:draw='urn:oasis:names:tc:opendocument:xmlns:drawing:1.0' \
         xmlns:math='http://www.w3.org/1998/Math/MathML' xmlns:x='urn:x'>{inside}</office:document-content>"
    );
    package(&[("mimetype", TEXT), ("content.xml", &content)])
}

#[test]
fn what_stands_around_the_text_is_unread_and_every_text_is_read() {
    let text = |words: &str| format!("<office:text><text:p>{words}</text:p></office:text>");
    let inside = format!(
        "<office:body> <x:before/>{}<x:between/>{}</office:body><x:after/><office:body>{}</office:body>",
        text("One"),
        text("Two"),
        text("Three")
    );
    // The first thing in the content says what it is, so the file needs a text first.
    let bytes = file(&inside.replace("<x:before/>", ""));
    let read = reading::read(&bytes).unwrap();
    assert_eq!(read.lines, ["One", "Two", "Three"]);
    let unread: Vec<_> = read.unread.iter().map(|unread| unread.name.local.as_str()).collect();
    assert_eq!(unread, ["between", "after"]);
}

#[test]
fn a_file_with_nothing_or_something_strange_as_its_content_is_damaged() {
    for inside in ["", "<office:body/>", "<office:body> <x:text/></office:body>"] {
        let error = OdfFile::open(&file(inside), ReadLimits::default())
            .map(drop)
            .unwrap_err();
        assert!(
            matches!(error, OpenError::Unreadable(Error::Damaged { .. })),
            "{inside}: {error}"
        );
    }
}

#[test]
fn whoever_ends_before_the_last_paragraph_is_told() {
    let bytes = file("<office:body><office:text><text:p/><text:p/></office:text></office:body>");
    let file = TextFile::open(&bytes, ReadLimits::default()).unwrap();
    let mut body = file.read_body().unwrap();
    body.next_block().unwrap();
    assert!(matches!(body.finish(), Err(Error::OutOfOrder(_))));
}

#[test]
fn words_where_there_should_be_none_are_still_words() {
    let bytes = file("<office:body><office:text>stray<text:p>One</text:p></office:text></office:body>");
    let lines = reading::read(&bytes).unwrap().lines;
    assert_eq!(lines.concat(), "strayOne");
}

#[test]
fn a_type_that_is_damaged_or_stopped_is_said_as_it_is() {
    let mut bytes = file("<office:body><office:text/></office:body>");
    let start = bytes
        .windows(TEXT.len())
        .position(|window| window == TEXT.as_bytes())
        .unwrap();
    let stop = StopSignal::new(|| true);
    let stopped = OdfFile::open(
        &bytes,
        ReadLimits {
            stop,
            ..ReadLimits::default()
        },
    )
    .map(drop);
    assert_eq!(stopped, Err(OpenError::Unreadable(Error::Stopped)));
    bytes[start] ^= 1;
    let error = OdfFile::open(&bytes, ReadLimits::default()).map(drop).unwrap_err();
    assert!(matches!(error, OpenError::Unreadable(Error::Damaged { part: Some(part), .. }) if part == "mimetype"));
}

#[test]
fn a_frame_can_hold_a_table_or_something_unknown() {
    let frame = "<text:p><draw:frame><draw:object><x:thing/></draw:object><table:table><table:table-row/></table:table></draw:frame></text:p>";
    let bytes = file(&format!(
        "<office:body><office:text>{frame}</office:text></office:body>"
    ));
    let file = TextFile::open(&bytes, ReadLimits::default()).unwrap();
    let mut body = file.read_body().unwrap();
    let Some(Block::Paragraph(paragraph)) = body.next_block().unwrap() else {
        panic!("no paragraph")
    };
    let [ParagraphItem::Shape(Shape::Frame(frame))] = paragraph.items.as_slice() else {
        panic!("{paragraph:?}")
    };
    let ShownInFrame::Table(table) = file.shown_in(frame).unwrap() else {
        panic!("{frame:?}")
    };
    assert_eq!(table.items.len(), 1);
}

#[test]
fn unknown_things_in_forms_and_formulas_hide_nothing_else() {
    let forms = "<office:forms><form:form><x:control/><form:text form:id='c'/></form:form></office:forms>";
    let bytes = file(&format!(
        "<office:body><office:text>{forms}</office:text></office:body>"
    ));
    let file_with_forms = TextFile::open(&bytes, ReadLimits::default()).unwrap();
    let Some(Block::Forms(forms)) = file_with_forms.read_body().unwrap().next_block().unwrap() else {
        panic!("no forms")
    };
    assert_eq!(forms.controls().keys().copied().collect::<Vec<_>>(), ["c"]);
    let formula = "<x:a><math:math><x:b><math:mi>a<math:mo>'</math:mo></math:mi></x:b></math:math></x:a>";
    let bytes = file(&format!(
        "<office:body><office:text><text:p>{formula}</text:p></office:text></office:body>"
    ));
    assert_eq!(reading::read(&bytes).unwrap().lines, ["a'"]);
}

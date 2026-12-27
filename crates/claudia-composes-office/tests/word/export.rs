//! A text into a Word file and back.

use claudia_composes::ExchangeText;
use claudia_composes_office::{WordFormat, write_text};
use claudia_exchange::ExchangeParagraph;
use claudia_office::{FileFormat, OfficeFormat, PieceWriter, WriteError};
use claudia_office_package::StopSignal;
use proptest::prelude::*;

use crate::import;

fn text(lines: &[&str]) -> ExchangeText {
    ExchangeText::new(lines.iter().map(|line| ExchangeParagraph::new(line)).collect())
}

/// Exports `text`, imports the file, and expects the same without a loss either way.
fn goes_there_and_back(text: &ExchangeText) {
    let file = write_text::<WordFormat>(text.clone(), StopSignal::never()).unwrap();
    assert!(file.report.is_empty());
    let imported = import(&file.bytes).unwrap();
    assert!(imported.report.is_empty(), "{:?}", imported.report);
    assert!(imported.text == *text, "{:?}", lines_of(&imported.text));
}

fn lines_of(text: &ExchangeText) -> Vec<&str> {
    text.paragraphs().iter().map(ExchangeParagraph::text).collect()
}

#[test]
fn whatever_a_person_can_type_goes_there_and_back() {
    for lines in [
        &[""][..],
        &["", "", ""],
        &["  two spaces before and after  ", " ", "\t", "a\tb\t"],
        &["one\ntwo", "\n", "\n\n three", "ends\n"],
        &["non\u{2011}breaking, soft\u{ad}hyphen, no\u{a0}break, \u{2003}wide\u{200b}"],
        &["<w:t> & \"quotes\" ]]> &amp;"],
        &["Straße, 漢字, עברית, 👩‍👩‍👧, \u{f04a}, \u{fffd}, \u{e000}, \u{10ffff}, e\u{301}"],
        &["bell\u{7}, zero\0, \u{fffe}, \u{85}next, \u{2029}paragraph, \r\nreturn"],
    ] {
        goes_there_and_back(&text(lines));
    }
}

fn any_line() -> impl Strategy<Value = String> {
    let special = proptest::sample::select(vec![
        ' ', '\t', '\n', '\r', '\u{a0}', '\u{ad}', '\u{2011}', '\u{f04a}', '\u{0}', '\u{ffff}', '<', '&', '\'',
    ]);
    let character = prop_oneof![special, any::<char>(), proptest::char::range('a', 'e')];
    proptest::collection::vec(character, 0..12).prop_map(String::from_iter)
}

proptest! {
    /// Must not break: E18.10. The key risk of an export: a character that a Word file writes in another way does not come back.
    #[test]
    fn must_not_break_a_text_exported_and_imported_again_is_the_same_text(
        lines in proptest::collection::vec(any_line(), 0..6)
    ) {
        goes_there_and_back(&ExchangeText::new(lines.iter().map(|line| ExchangeParagraph::new(line)).collect()));
    }
}

#[test]
fn the_same_text_gives_the_same_file() {
    let write = || write_text::<WordFormat>(text(&["Dear Ben,", "bye"]), StopSignal::never()).unwrap();
    assert_eq!(write(), write());
    assert_eq!(WordFormat::FILE_FORMAT, FileFormat::Docx);
}

#[test]
fn the_paragraphs_of_two_pieces_follow_each_other() {
    let mut writer = WordFormat::write(StopSignal::never()).unwrap();
    writer.write_piece(text(&["a"])).unwrap();
    writer.write_piece(text(&["b", "c"])).unwrap();
    let imported = import(&writer.finish().unwrap().bytes).unwrap();
    assert_eq!(lines_of(&imported.text), ["a", "b", "c"]);
}

#[test]
fn an_export_stops_without_a_file() {
    let stopped = write_text::<WordFormat>(text(&["a", "b"]), StopSignal::new(|| true));
    assert_eq!(stopped, Err(WriteError::Stopped));
}

//! A text into an `OpenDocument` file and back.

use claudia_composes::ExchangeText;
use claudia_composes_office::{OdtFormat, WordFormat, read_text, write_text};
use claudia_exchange::ExchangeParagraph;
use claudia_office::{FileFormat, OfficeFormat, PieceWriter, WriteError};
use claudia_office_package::{Package, ReadLimits, StopSignal};
use proptest::prelude::*;

use crate::{import, lines};

fn text(lines: &[&str]) -> ExchangeText {
    ExchangeText::new(lines.iter().map(|line| ExchangeParagraph::new(line)).collect())
}

/// Exports `text`, imports the file, and expects the same without a loss either way.
fn goes_there_and_back(text: &ExchangeText) {
    let file = write_text::<OdtFormat>(text.clone(), StopSignal::never()).unwrap();
    assert!(file.report.is_empty());
    let imported = import(&file.bytes).unwrap();
    assert!(imported.report.is_empty(), "{:?}", imported.report);
    assert!(imported.text == *text, "{:?}", lines(&imported));
}

/// "Words that are easily damaged on the way", and "Ben sends the file back unchanged".
#[test]
fn whatever_a_person_can_type_goes_there_and_back() {
    for lines in [
        &[""][..],
        &["", "", ""],
        &["Dear Ben,", "Meet me at noon."],
        &["Grüße, Žofie", "你好", "🙂", "👩‍👩‍👧"],
        &["one", "", "three"],
        &[
            "  two spaces before and after  ",
            " ",
            "\t",
            "a\tb\t",
            "three   in a row",
            "   ",
        ],
        &[
            "one\ntwo",
            "\n",
            "\n\n three",
            "ends\n",
            "blank \n around",
            "tab \t around",
        ],
        &["non\u{2011}breaking, soft\u{ad}hyphen, no\u{a0}break, \u{2003}wide\u{200b}"],
        &["a < b & c > d", "<text:p> & \"quotes\" ]]> &amp;"],
        &["Straße, 漢字, עברית, \u{f04a}, \u{fffd}, \u{e000}, \u{10ffff}, e\u{301}"],
        &["bell\u{7}, zero\0, \u{fffe}, \u{85}next, \u{2029}paragraph, \r\nreturn"],
    ] {
        goes_there_and_back(&text(lines));
    }
}

fn any_line() -> impl Strategy<Value = String> {
    let special = proptest::sample::select(vec![
        ' ', ' ', '\t', '\n', '\r', '\u{a0}', '\u{ad}', '\u{2011}', '\u{f04a}', '\u{0}', '\u{ffff}', '<', '&', '\'',
    ]);
    let character = prop_oneof![special, any::<char>(), proptest::char::range('a', 'e')];
    proptest::collection::vec(character, 0..12).prop_map(String::from_iter)
}

proptest! {
    /// Must not break: E18.10. The key risk of an export: a character that an OpenDocument file writes in another way does not
    /// come back.
    #[test]
    fn must_not_break_a_text_exported_and_imported_again_is_the_same_text(
        lines in proptest::collection::vec(any_line(), 0..6)
    ) {
        goes_there_and_back(&ExchangeText::new(lines.iter().map(|line| ExchangeParagraph::new(line)).collect()));
    }
}

/// Must not break: E18.10. The key risk of an export: it says more than the text. Each part is searched as it is unpacked.
#[test]
fn must_not_break_nothing_but_the_text_is_in_the_file() {
    let file = write_text::<OdtFormat>(text(&["Dear Ben,", "Meet me at noon."]), StopSignal::never()).unwrap();
    let package = Package::open(&file.bytes, ReadLimits::default()).unwrap();
    let parts: Vec<_> = package.part_names().map(str::to_owned).collect();
    assert_eq!(
        parts,
        ["META-INF/manifest.xml", "content.xml", "mimetype", "styles.xml"]
    );
    let mut words = String::new();
    for name in &parts {
        let part = String::from_utf8(package.read_part(name).unwrap()).unwrap();
        for trace in [
            "creator",
            "date",
            "generator",
            "rsid",
            "meta:",
            "dc:",
            "xml:id",
            "text:id",
            "tracked",
            "claudia",
        ] {
            assert!(!part.contains(trace), "{name}: {trace}");
        }
        if name == "mimetype" {
            continue;
        }
        // What stands between the tags is all that it says.
        words.extend(
            part.split('>')
                .filter_map(|piece| piece.split('<').next())
                .map(str::trim),
        );
    }
    assert_eq!(words, "Dear Ben,Meet me at noon.");
}

#[test]
fn a_word_file_goes_on_as_an_opendocument_text() {
    let word = std::fs::read(crate::folder("tests/office/docx/letter.docx")).unwrap();
    let letter = read_text::<WordFormat>(&word, ReadLimits::default()).unwrap();
    assert!(letter.report.is_empty());
    goes_there_and_back(&letter.text);
}

#[test]
fn the_same_text_gives_the_same_file() {
    let write = || write_text::<OdtFormat>(text(&["Dear Ben,", "bye"]), StopSignal::never()).unwrap();
    assert_eq!(write(), write());
    assert_eq!(OdtFormat::FILE_FORMAT, FileFormat::Odt);
}

#[test]
fn the_paragraphs_of_two_pieces_follow_each_other() {
    let mut writer = OdtFormat::write(StopSignal::never()).unwrap();
    writer.write_piece(text(&["a"])).unwrap();
    writer.write_piece(text(&["b", "c"])).unwrap();
    let imported = import(&writer.finish().unwrap().bytes).unwrap();
    assert_eq!(lines(&imported), ["a", "b", "c"]);
}

#[test]
fn an_export_stops_without_a_file() {
    let stopped = write_text::<OdtFormat>(text(&["a", "b"]), StopSignal::new(|| true));
    assert_eq!(stopped, Err(WriteError::Stopped));
}

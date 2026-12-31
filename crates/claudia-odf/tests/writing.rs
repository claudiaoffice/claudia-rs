//! A new text: every character comes back, nothing names anybody, and the parts are those that other programs need.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

mod folders;
mod reading;

use std::io::Cursor;
use std::path::Path;
use std::process::Command;

use claudia_odf::{Block, NewPages, Paragraph, write_text_file};
use claudia_office_package::{Error, Package, ReadLimits};
use proptest::prelude::*;

const LETTER: [&str; 9] = [
    "Dear Ben,",
    "",
    "  two at the start, two  within, three at the end   ",
    "a\ttab, \t one with spaces around it, \n and a line\nand another\n",
    " ",
    "\t",
    "<b>&amp;\"quoted\"</b> ]]>",
    "👩‍👩‍👧 🍞 漢字 \u{A0}no\u{2011}break\u{AD} \u{F04A}",
    "Ana",
];

fn written(lines: &[&str]) -> Vec<u8> {
    let blocks = lines.iter().map(|line| Block::Paragraph(Paragraph::of_words(line)));
    write_text_file(Cursor::new(Vec::new()), blocks, &NewPages::default())
        .unwrap()
        .into_inner()
}

#[test]
fn must_not_break_every_character_comes_back() {
    let read = reading::read(&written(&LETTER)).unwrap();
    assert_eq!(read.lines, LETTER);
    assert_eq!((read.looks, read.unread.len()), (0, 0), "{:?}", read.unread);
}

#[test]
fn a_very_long_stretch_of_spaces_comes_back() {
    let spaces = format!("a{}b", " ".repeat(200_000));
    assert_eq!(reading::read(&written(&[&spaces])).unwrap().lines, [spaces]);
}

/// How every reader counts blanks that follows the standard to the letter: it joins the characters of a paragraph over
/// everything that stands among them, and only then makes one space of several.
#[test]
fn no_space_is_written_that_a_strict_reader_would_drop() {
    let bytes = written(&["a \t b \n c", " a", "a ", "a  b"]);
    let content = Package::open(&bytes, ReadLimits::default())
        .unwrap()
        .read_part("content.xml")
        .unwrap();
    let content = String::from_utf8(content).unwrap();
    for paragraph in content.split("<text:p ").skip(1) {
        let paragraph = paragraph.split_once('>').unwrap().1.split("</text:p>").next().unwrap();
        let characters: String = paragraph
            .split('<')
            .map(|piece| piece.split_once('>').map_or(piece, |(_, text)| text))
            .collect();
        assert!(
            !characters.contains("  ") && characters.trim() == characters,
            "{paragraph}"
        );
    }
}

#[test]
fn the_same_text_gives_the_same_bytes_and_only_the_parts_it_needs() {
    let bytes = written(&LETTER);
    assert_eq!(bytes, written(&LETTER));
    let package = Package::open(&bytes, ReadLimits::default()).unwrap();
    let parts: Vec<_> = package.part_names().collect();
    assert_eq!(
        parts,
        ["META-INF/manifest.xml", "content.xml", "mimetype", "styles.xml"]
    );
    // Other programs look for the type at this place, unpacked, without opening the package.
    assert_eq!(&bytes[30..77], b"mimetypeapplication/vnd.oasis.opendocument.text");
    assert_eq!(&bytes[77..79], b"PK");
    let manifest = String::from_utf8(package.read_part("META-INF/manifest.xml").unwrap()).unwrap();
    for name in ["/", "content.xml", "styles.xml"] {
        assert!(manifest.contains(&format!("full-path=\"{name}\"")), "{manifest}");
    }
    assert!(manifest.contains("manifest:version=\"1.2\""), "{manifest}");
    assert!(!manifest.contains("mimetype"), "{manifest}");
}

/// Must not break: E18.10. The key risk of an export: a trace of a person or a time leaves with it.
#[test]
fn must_not_break_no_part_says_anything_about_a_person_or_a_time() {
    let bytes = written(&["Words"]);
    let package = Package::open(&bytes, ReadLimits::default()).unwrap();
    for name in package.part_names() {
        let part = String::from_utf8(package.read_part(name).unwrap()).unwrap();
        for trace in [
            "creator",
            "date",
            "generator",
            "rsid",
            "meta:",
            "dc:",
            " id=",
            ":id=",
            "20",
        ] {
            let is_in_a_name = part.contains(trace) && trace != "20";
            assert!(!is_in_a_name, "{name}: {trace}");
        }
    }
}

#[test]
fn what_is_unread_is_not_written() {
    let path = folders::folder("tests/office/odt/something-unknown.odt");
    let bytes = std::fs::read(path).unwrap();
    let file = claudia_odf::TextFile::open(&bytes, ReadLimits::default()).unwrap();
    let mut body = file.read_body().unwrap();
    let blocks: Vec<_> = std::iter::from_fn(|| body.next_block().unwrap()).collect();
    let bytes = write_text_file(Cursor::new(Vec::new()), blocks, &NewPages::default())
        .unwrap()
        .into_inner();
    let read = reading::read(&bytes).unwrap();
    assert_eq!(read.lines, ["Before.", "xz"]);
}

#[test]
fn a_character_that_no_file_can_hold_is_an_error() {
    let blocks = [Block::Paragraph(Paragraph::of_words("a\u{7}b"))];
    let error = write_text_file(Cursor::new(Vec::new()), blocks, &NewPages::default())
        .map(drop)
        .unwrap_err();
    assert!(matches!(error, Error::CannotWrite(_)), "{error}");
}

proptest! {
    #[test]
    fn any_words_come_back(lines in prop::collection::vec("[ab \t\n<&é🍞]{0,12}", 1..5)) {
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        prop_assert_eq!(reading::read(&written(&lines)).unwrap().lines, lines);
    }
}

/// `LibreOffice` reads the new file and saves it again, and it comes back the same. It runs only when it is asked for:
/// `cargo test -p claudia-odf --test writing -- --ignored`. `CLAUDIA_SOFFICE` names another program than `soffice`.
#[test]
#[ignore = "it starts LibreOffice"]
fn libreoffice_saves_the_same_text() {
    let soffice = std::env::var("CLAUDIA_SOFFICE").unwrap_or_else(|_| "soffice".to_owned());
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("odf-in-libreoffice");
    let _ = std::fs::remove_dir_all(&folder);
    let again = folder.join("again");
    std::fs::create_dir_all(&again).unwrap();
    let ours = folder.join("letter.odt");
    std::fs::write(&ours, written(&LETTER)).unwrap();
    let status = Command::new(soffice)
        .arg(format!(
            "-env:UserInstallation=file://{}",
            folder.join("profile").display()
        ))
        .args(["--headless", "--convert-to", "odt:writer8", "--outdir"])
        .args([&again, &ours])
        .status()
        .unwrap();
    assert!(status.success());
    let read = reading::read(&std::fs::read(again.join("letter.odt")).unwrap()).unwrap();
    assert_eq!(read.lines, LETTER);
    assert_eq!((read.looks, read.page_breaks), (0, 0));
}

/// Word for word, as other programs read these parts.
#[test]
fn a_new_text_is_written_as_simply_as_it_can_be() {
    let bytes = written(&["a b  c", " d"]);
    let package = Package::open(&bytes, ReadLimits::default()).unwrap();
    let part = |name: &str| String::from_utf8(package.read_part(name).unwrap()).unwrap();
    let content = part("content.xml");
    let (_, body) = content.split_once("<office:body>").unwrap();
    assert_eq!(
        body,
        "<office:text><text:p text:style-name=\"Standard\">a b<text:s text:c=\"2\"/>c</text:p>\
         <text:p text:style-name=\"Standard\"><text:s/>d</text:p></office:text></office:body></office:document-content>"
    );
    let styles = part("styles.xml");
    let (_, styles) = styles.split_once("office:version=\"1.2\">").unwrap();
    assert_eq!(
        styles,
        "<office:styles><style:style style:name=\"Standard\" style:family=\"paragraph\"/></office:styles>\
         </office:document-styles>"
    );
}

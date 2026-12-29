//! `LibreOffice` opens what claudia exports, and reads the same words: the scenarios "in Word and `LibreOffice`" of
//! `doc/specs/e18-10/word-export.feature` and `opendocument.feature`. And what it saves in either format is told of in the same way.
//! These tests start `LibreOffice`, so they run only when they are asked for, and fail
//! where it is missing; the job "libreoffice" of the gate runs them on every push:
//!
//! ```sh
//! cargo test -p claudia-composes-office --test libreoffice -- --ignored
//! ```
//!
//! `CLAUDIA_SOFFICE` names another program than `soffice`.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

use claudia_composes::{EXCHANGE_TEXT_LIMIT, ExchangeText};
use claudia_composes_office::{ImportedText, OdtFormat, WordFormat, read_text, write_text};
use claudia_exchange::ExchangeParagraph;
use claudia_office::{Loss, LossEffect, LossKind, OfficeFormat};
use claudia_office_package::{ReadLimits, StopSignal};

/// A folder for the files and the `LibreOffice` profile of one test, made anew.
fn folder(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("libreoffice-{test}"));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// Has `LibreOffice` open each of `files` and save it as `kind` in a folder of that name in `folder`. It has a profile of its own, so that it neither
/// meets one that is open nor changes how a person set theirs up.
fn saved_as(kind: &str, folder: &Path, files: &[PathBuf]) -> Vec<PathBuf> {
    let program = std::env::var("CLAUDIA_SOFFICE").unwrap_or_else(|_| "soffice".to_owned());
    let profile = folder.join("profile").display().to_string().replace(' ', "%20");
    let profile = format!("-env:UserInstallation=file://{profile}");
    let out = folder.join(kind);
    let output = Command::new(&program)
        .args([&profile, "--headless", "--convert-to", kind, "--outdir"])
        .arg(&out)
        .args(files)
        .output()
        .unwrap_or_else(|error| panic!("LibreOffice is needed here, and {program} does not start: {error}"));
    // It says that all went well also when it could not open a file: only the file it saved tells.
    let saved: Vec<PathBuf> = files
        .iter()
        .map(|file| out.join(file.file_name().unwrap()).with_extension(kind))
        .collect();
    for file in &saved {
        assert!(file.exists(), "{} was not saved: {output:?}", file.display());
    }
    saved
}

/// Exports `lines`, a paragraph each, to the file `name` of the format `F` in `folder`.
fn exported<F: OfficeFormat<Piece = ExchangeText>>(folder: &Path, name: &str, lines: &[&str]) -> PathBuf {
    let paragraphs = lines.iter().map(|line| ExchangeParagraph::new(line)).collect();
    let file = write_text::<F>(ExchangeText::new(paragraphs), StopSignal::never()).unwrap();
    let path = folder.join(name).with_extension(F::FILE_FORMAT.code());
    std::fs::write(&path, file.bytes).unwrap();
    path
}

fn imported<F: OfficeFormat<Piece = ExchangeText>>(path: &Path) -> ImportedText {
    let read = read_text::<F>(&std::fs::read(path).unwrap(), ReadLimits::default());
    read.unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn lines(imported: &ImportedText) -> Vec<&str> {
    let paragraphs = imported.text.paragraphs().iter();
    paragraphs.map(ExchangeParagraph::text).collect()
}

/// A line of a report.
type Line = (LossEffect, LossKind, u32);

fn told(imported: &ImportedText) -> Vec<Line> {
    let line = |loss: &Loss| (loss.effect(), loss.kind(), loss.count().get());
    imported.report.losses().map(line).collect()
}

/// The paragraphs of a flat `OpenDocument` text as `LibreOffice` saves it: their words, with `\t` for a tab and `\n` for the end
/// of a line. Not read with claudia's own reader, which is on trial here.
fn paragraphs(flat: &Path) -> Vec<String> {
    let xml = std::fs::read_to_string(flat).unwrap();
    let (_, body) = xml.split_once("<office:text").unwrap();
    let (body, _) = body.split_once("</office:text>").unwrap();
    let mut paragraphs: Vec<String> = Vec::new();
    let mut inside = false;
    for piece in body.split('<').skip(1) {
        let (tag, words) = piece.split_once('>').unwrap();
        let name = tag.split([' ', '/']).find(|name| !name.is_empty()).unwrap_or_default();
        match (tag.starts_with('/'), name) {
            (true, "text:p") => inside = false,
            (false, "text:p") => {
                paragraphs.push(String::new());
                inside = !tag.ends_with('/');
            }
            (false, "text:tab") => paragraphs.last_mut().unwrap().push('\t'),
            (false, "text:line-break") => paragraphs.last_mut().unwrap().push('\n'),
            (false, "text:s") => {
                let count = tag
                    .split_once("text:c=\"")
                    .map_or("1", |(_, count)| count.split('"').next().unwrap());
                let spaces = " ".repeat(count.parse().unwrap());
                paragraphs.last_mut().unwrap().push_str(&spaces);
            }
            _ => {}
        }
        if inside {
            let words = words.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"");
            let words = words.replace("&apos;", "'").replace("&amp;", "&");
            paragraphs.last_mut().unwrap().push_str(&words);
        }
    }
    paragraphs
}

/// Must not break: E18.10. The key risk of an export: Ben can't open the file, or reads something else than Ana wrote. "Words that
/// are easily damaged on the way", and "An empty text".
#[test]
#[ignore = "needs LibreOffice: cargo test -p claudia-composes-office --test libreoffice -- --ignored"]
fn must_not_break_libreoffice_reads_what_was_written() {
    reads_what_was_written::<WordFormat>("words");
}

/// As [`must_not_break_libreoffice_reads_what_was_written`], for the other format.
#[test]
#[ignore = "needs LibreOffice: cargo test -p claudia-composes-office --test libreoffice -- --ignored"]
fn must_not_break_libreoffice_reads_what_was_written_as_opendocument() {
    reads_what_was_written::<OdtFormat>("words-odt");
}

fn reads_what_was_written<F: OfficeFormat<Piece = ExchangeText>>(test: &str) {
    let folder = folder(test);
    let texts: &[(&str, &[&str])] = &[
        ("letter", &["Dear Ben,", "Meet me at noon."]),
        ("languages", &["Grüße, Žofie", "你好", "שלום"]),
        ("emoji", &["🙂", "👩‍👩‍👧"]),
        ("signs", &["a < b & c > d", "\"quoted\" & 'quoted' &amp; ]]>"]),
        (
            "spaces",
            &[
                "two  spaces and a\ttab",
                "  before and after  ",
                "\t",
                " ",
                "three   in a row",
            ],
        ),
        ("empty-paragraph", &["one", "", "three", ""]),
        ("line-end", &["a line that ends\nearly", "\n", "two\n\nends\n"]),
        ("hyphens", &["non\u{2011}breaking, soft\u{ad}hyphen, no\u{a0}break"]),
        ("empty", &[""]),
    ];
    let files: Vec<PathBuf> = texts
        .iter()
        .map(|(name, lines)| exported::<F>(&folder, name, lines))
        .collect();
    for ((name, lines), flat) in texts.iter().zip(saved_as("fodt", &folder, &files)) {
        assert_eq!(paragraphs(&flat), *lines, "{name}");
    }
}

/// The longest text that comes back by an import, about 1,700 pages.
#[test]
#[ignore = "needs LibreOffice: cargo test -p claudia-composes-office --test libreoffice -- --ignored"]
fn libreoffice_reads_a_very_long_text() {
    let folder = folder("long");
    let line = "Meet me at noon, and bring bread. ".repeat(15);
    let lines: Vec<String> = (0..EXCHANGE_TEXT_LIMIT / (line.len() + 10))
        .map(|number| format!("{number} {line}"))
        .collect();
    let lines: Vec<&str> = lines.iter().map(|line| line.trim_end()).collect();
    let files = [
        exported::<WordFormat>(&folder, "word", &lines),
        exported::<OdtFormat>(&folder, "odt", &lines),
    ];
    for flat in saved_as("fodt", &folder, &files) {
        let read = paragraphs(&flat);
        assert!(
            read == lines,
            "{}: {} paragraphs, not {}",
            flat.display(),
            read.len(),
            lines.len()
        );
    }
}

/// "Ben corrects a word in `LibreOffice`", saves the file and sends it back: only that word is another.
#[test]
#[ignore = "needs LibreOffice: cargo test -p claudia-composes-office --test libreoffice -- --ignored"]
fn a_word_corrected_in_libreoffice_comes_back() {
    comes_back_corrected::<WordFormat>("corrected");
    comes_back_corrected::<OdtFormat>("corrected-odt");
}

fn comes_back_corrected<F: OfficeFormat<Piece = ExchangeText>>(test: &str) {
    let folder = folder(test);
    let file = exported::<F>(&folder, "Report", &["Dear Ben,", "Meet me at noon."]);
    // LibreOffice opens Ana's file; the word is changed in what it has open, and it saves that in the format it came in.
    let open = saved_as("fodt", &folder, &[file]).remove(0);
    let corrected = std::fs::read_to_string(&open).unwrap().replace("noon", "one");
    std::fs::write(&open, corrected).unwrap();
    let back = imported::<F>(&saved_as(F::FILE_FORMAT.code(), &folder, &[open])[0]);
    assert_eq!(lines(&back), ["Dear Ben,", "Meet me at one."]);
    assert!(back.report.is_empty(), "{:?}", back.report);
}

/// "A Word file goes on as an `OpenDocument` text".
#[test]
#[ignore = "needs LibreOffice: cargo test -p claudia-composes-office --test libreoffice -- --ignored"]
fn a_word_file_goes_on_as_an_opendocument_text() {
    let folder = folder("goes-on");
    let letter = imported::<WordFormat>(&repository("tests/office/docx/letter.docx"));
    assert!(letter.report.is_empty(), "everything in it came along");
    let goes_on = exported::<OdtFormat>(&folder, "letter", &lines(&letter));
    assert_eq!(paragraphs(&saved_as("fodt", &folder, &[goes_on])[0]), lines(&letter));
}

/// A file of the repository.
fn repository(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
}

/// Must not break: E18.10. The key risk of two formats: the same thing has other words in each, or is told of in one only. "The
/// same text as a Word file and as an `OpenDocument` text": `LibreOffice` opens each text and saves it twice.
#[test]
#[ignore = "needs LibreOffice: cargo test -p claudia-composes-office --test libreoffice -- --ignored"]
fn must_not_break_a_text_saved_in_both_formats_says_the_same() {
    use LossEffect::{Changed, Gone};
    let folder = folder("both");
    let texts: &[(&str, &[Line])] = &[
        ("letter", &[]),
        ("letter-of-libreoffice", &[]),
        ("look", &[(Changed, LossKind::TextLook, 1)]),
        ("table-of-bread", &[(Changed, LossKind::Table, 1)]),
        ("text-box", &[(Changed, LossKind::TextBox, 1)]),
        (
            "comment-header-footer",
            &[(Gone, LossKind::Comment, 1), (Gone, LossKind::HeaderOrFooter, 2)],
        ),
        // It makes every link blue and underlined.
        (
            "link",
            &[(Changed, LossKind::TextLook, 1), (Changed, LossKind::Link, 1)],
        ),
        ("page-number", &[(Changed, LossKind::UpdatingField, 1)]),
        ("report", &[(Changed, LossKind::Footnote, 2)]),
        ("tracked-changes-in-words", &[(Changed, LossKind::TrackedChange, 2)]),
    ];
    let files: Vec<PathBuf> = texts
        .iter()
        .map(|(name, _)| repository("tests/office/odt").join(name).with_extension("odt"))
        .collect();
    let as_word = saved_as("docx", &folder, &files);
    let as_odt = saved_as("odt", &folder, &files);
    for (((name, expected), word), odt) in texts.iter().zip(as_word).zip(as_odt) {
        let (word, odt) = (imported::<WordFormat>(&word), imported::<OdtFormat>(&odt));
        assert_eq!(lines(&odt), lines(&word), "{name}");
        assert_eq!(told(&odt), *expected, "{name} as OpenDocument");
        assert_eq!(told(&word), *expected, "{name} as a Word file");
    }
}

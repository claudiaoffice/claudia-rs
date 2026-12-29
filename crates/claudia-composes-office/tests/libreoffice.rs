//! `LibreOffice` opens what claudia exports, and reads the same words: the scenarios "in Word and `LibreOffice`" of
//! `doc/specs/e18-10/word-export.feature`. These tests start `LibreOffice`, so they run only when they are asked for, and fail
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
use claudia_composes_office::{WordFormat, read_text, write_text};
use claudia_exchange::ExchangeParagraph;
use claudia_office_package::{ReadLimits, StopSignal};

/// A folder for the files and the `LibreOffice` profile of one test, made anew.
fn folder(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("libreoffice-{test}"));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// Has `LibreOffice` open each of `files` in `folder` and save it as `kind` there. It has a profile of its own, so that it neither
/// meets one that is open nor changes how a person set theirs up.
fn saved_as(kind: &str, folder: &Path, files: &[PathBuf]) -> Vec<PathBuf> {
    let program = std::env::var("CLAUDIA_SOFFICE").unwrap_or_else(|_| "soffice".to_owned());
    let profile = folder.join("profile").display().to_string().replace(' ', "%20");
    let profile = format!("-env:UserInstallation=file://{profile}");
    let output = Command::new(&program)
        .args([&profile, "--headless", "--convert-to", kind, "--outdir"])
        .arg(folder)
        .args(files)
        .output()
        .unwrap_or_else(|error| panic!("LibreOffice is needed here, and {program} does not start: {error}"));
    // It says that all went well also when it could not open a file: only the file it saved tells.
    let saved: Vec<PathBuf> = files.iter().map(|file| file.with_extension(kind)).collect();
    for file in &saved {
        assert!(file.exists(), "{} was not saved: {output:?}", file.display());
    }
    saved
}

/// Exports `lines`, a paragraph each, to the Word file `name` in `folder`.
fn exported(folder: &Path, name: &str, lines: &[&str]) -> PathBuf {
    let paragraphs = lines.iter().map(|line| ExchangeParagraph::new(line)).collect();
    let file = write_text::<WordFormat>(ExchangeText::new(paragraphs), StopSignal::never()).unwrap();
    let path = folder.join(name).with_extension("docx");
    std::fs::write(&path, file.bytes).unwrap();
    path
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
    let folder = folder("words");
    let texts: &[(&str, &[&str])] = &[
        ("letter", &["Dear Ben,", "Meet me at noon."]),
        ("languages", &["Grüße, Žofie", "你好", "שלום"]),
        ("emoji", &["🙂", "👩‍👩‍👧"]),
        ("signs", &["a < b & c > d", "\"quoted\" & 'quoted' &amp; ]]>"]),
        ("spaces", &["two  spaces and a\ttab", "  before and after  ", "\t", " "]),
        ("empty-paragraph", &["one", "", "three", ""]),
        ("line-end", &["a line that ends\nearly", "\n", "two\n\nends\n"]),
        ("hyphens", &["non\u{2011}breaking, soft\u{ad}hyphen, no\u{a0}break"]),
        ("empty", &[""]),
    ];
    let files: Vec<PathBuf> = texts
        .iter()
        .map(|(name, lines)| exported(&folder, name, lines))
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
    let file = exported(&folder, "long", &lines);
    let read = paragraphs(&saved_as("fodt", &folder, &[file])[0]);
    assert!(read == lines, "{} paragraphs, not {}", read.len(), lines.len());
}

/// "Ben corrects a word in `LibreOffice`", saves the file and sends it back: only that word is another.
#[test]
#[ignore = "needs LibreOffice: cargo test -p claudia-composes-office --test libreoffice -- --ignored"]
fn a_word_corrected_in_libreoffice_comes_back() {
    let folder = folder("corrected");
    let file = exported(&folder, "Report", &["Dear Ben,", "Meet me at noon."]);
    // LibreOffice opens Ana's file; the word is changed in what it has open, and it saves that as a Word file.
    let open = saved_as("fodt", &folder, &[file]).remove(0);
    let corrected = std::fs::read_to_string(&open).unwrap().replace("noon", "one");
    std::fs::write(&open, corrected).unwrap();
    let back = std::fs::read(saved_as("docx", &folder, &[open]).remove(0)).unwrap();
    let imported = read_text::<WordFormat>(&back, ReadLimits::default()).unwrap();
    let words = imported.text.paragraphs().iter().map(ExchangeParagraph::text);
    assert_eq!(words.collect::<Vec<_>>(), ["Dear Ben,", "Meet me at one."]);
    assert!(imported.report.is_empty(), "{:?}", imported.report);
}

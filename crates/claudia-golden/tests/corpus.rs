//! The corpus in `tests/golden/` and a stub exporter checked against it, as an exporter of the Rust core will be.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use claudia_golden::{Case, cases, compare, corpus_dir};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

fn case(name: &str) -> Outcome<Case> {
    let found = cases(&corpus_dir())?.into_iter().find(|case| case.name == name);
    Ok(found.ok_or_else(|| format!("no case {name}"))?)
}

fn read(path: &Path) -> Outcome<Vec<u8>> {
    Ok(fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?)
}

/// An exporter that writes what the Python core wrote.
fn stub_export(case: &Case) -> Outcome<Vec<u8>> {
    read(&case.export)
}

/// The package `data` with each part's bytes as `rewrite` makes them from its name and bytes.
fn rewritten(data: &[u8], rewrite: impl Fn(&str, Vec<u8>) -> Outcome<Vec<u8>>) -> Outcome<Vec<u8>> {
    let mut archive = ZipArchive::new(Cursor::new(data))?;
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index)?;
        let name = file.name()?.into_owned();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        writer.start_file(name.as_str(), SimpleFileOptions::default())?;
        writer.write_all(&rewrite(&name, bytes)?)?;
    }
    Ok(writer.finish()?.into_inner())
}

/// The package `data` with `from` replaced by `to` in its part `part`.
fn changed(data: &[u8], part: &str, from: &str, to: &str) -> Outcome<Vec<u8>> {
    rewritten(data, |name, bytes| {
        if name != part {
            return Ok(bytes);
        }
        let text = String::from_utf8(bytes)?;
        if !text.contains(from) {
            return Err(format!("{part} has no {from}").into());
        }
        Ok(text.replacen(from, to, 1).into_bytes())
    })
}

#[test]
fn the_corpus_holds_every_file_of_the_library_with_its_export() -> Outcome {
    let mut formats = BTreeMap::new();
    for case in cases(&corpus_dir())? {
        assert!(case.source.is_file() && case.export.is_file(), "{case:?}");
        *formats.entry(case.format).or_insert(0) += 1;
    }
    let expected = [
        ("docx", 10),
        ("odp", 6),
        ("ods", 8),
        ("odt", 11),
        ("pptx", 5),
        ("xlsx", 9),
    ];
    assert_eq!(
        formats,
        expected
            .into_iter()
            .map(|(format, count)| (format.to_owned(), count))
            .collect()
    );
    Ok(())
}

#[test]
fn the_cases_are_named_by_their_folders_in_order() -> Outcome {
    let names: Vec<String> = cases(&corpus_dir())?.into_iter().map(|case| case.name).collect();
    assert_eq!(names.first().map(String::as_str), Some("docx/beyond-claudia/image"));
    assert!(names.is_sorted(), "{names:?}");
    let lists = case("docx/lists")?;
    let files = (lists.source.file_name(), lists.export.file_name());
    assert_eq!(files, (Some("source.docx".as_ref()), Some("export.docx".as_ref())));
    Ok(())
}

#[test]
fn a_stub_exporter_that_writes_the_golden_file_passes_every_case() -> Outcome {
    for case in cases(&corpus_dir())? {
        let differences = compare(&read(&case.export)?, &stub_export(&case)?)?;
        assert!(differences.is_empty(), "{}: {differences:?}", case.name);
    }
    Ok(())
}

#[test]
fn an_export_laid_out_otherwise_passes_every_case_with_every_xml_part_read() -> Outcome {
    for case in cases(&corpus_dir())? {
        let golden = read(&case.export)?;
        let laid_out = rewritten(&golden, |name, mut bytes| {
            if [".xml", ".rels"]
                .iter()
                .any(|end| name.to_ascii_lowercase().ends_with(end))
            {
                bytes.extend_from_slice(b"\n");
            }
            Ok(bytes)
        })?;
        let differences = compare(&golden, &laid_out).map_err(|e| format!("{}: {e}", case.name))?;
        assert!(differences.is_empty(), "{}: {differences:?}", case.name);
    }
    Ok(())
}

/// Must not break: E18.0. The key risk of the golden-file corpus: an exporter writes something a person would see
/// differently, and the comparison lets it pass.
#[test]
fn must_not_break_an_export_with_a_changed_paragraph_fails_and_says_where() -> Outcome {
    let case = case("docx/lists")?;
    let golden = read(&case.export)?;
    let export = changed(
        &stub_export(&case)?,
        "word/document.xml",
        "<w:t>Milk</w:t>",
        "<w:t>Oat milk</w:t>",
    )?;
    let reported: Vec<String> = compare(&golden, &export)?.iter().map(ToString::to_string).collect();
    let place = "/w:document/w:body[1]/w:p[3]/w:r[1]/w:t[1]/text()[1]";
    assert_eq!(
        reported,
        [format!(
            r#"word/document.xml at {place}: expected text "Milk", found text "Oat milk""#
        )]
    );
    Ok(())
}

#[test]
fn a_case_without_its_export_is_refused() -> Outcome {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("corpus-without-export");
    let folder = root.join("docx").join("lone");
    fs::create_dir_all(&folder)?;
    fs::write(folder.join("source.docx"), b"")?;
    let refused = cases(&root).map_err(|e| e.to_string());
    assert_eq!(refused, Err("the case docx/lone has no export.docx".to_owned()));
    Ok(())
}

#[test]
fn a_case_with_two_source_files_is_refused() -> Outcome {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("corpus-with-two-sources");
    let folder = root.join("docx").join("twice");
    fs::create_dir_all(&folder)?;
    for name in ["source.docx", "export.docx", "source.odt", "export.odt"] {
        fs::write(folder.join(name), b"")?;
    }
    let refused = cases(&root).map_err(|e| e.to_string());
    assert_eq!(
        refused,
        Err("the case docx/twice has more than one source file".to_owned())
    );
    Ok(())
}

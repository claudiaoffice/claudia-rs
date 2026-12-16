//! Two office files compared as packages, part by part.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read};

use zip::ZipArchive;

use crate::difference::{Difference, Error};
use crate::{tree, xml};

/// The parts of a package by name.
type Parts = BTreeMap<String, Vec<u8>>;

/// The differences between the package `expected` and the package `found`: one for each part that one of them lacks,
/// and the first difference of each part both have, in the order of the parts' names. An XML part (a name ending in
/// `.xml`, `.rels`, `.vml`, `.rdf` or `.svg`) is compared as a tree (see the crate's documentation), any other part by its bytes.
///
/// # Errors
///
/// When either file is not a zip package, or an XML part of either is not well-formed.
pub fn compare(expected: &[u8], found: &[u8]) -> Result<Vec<Difference>, Error> {
    let (expected, found) = (parts(expected, "expected")?, parts(found, "found")?);
    let names: BTreeSet<&String> = expected.keys().chain(found.keys()).collect();
    let mut differences = Vec::new();
    for name in names {
        differences.extend(part(name, expected.get(name), found.get(name))?);
    }
    Ok(differences)
}

/// The parts of the package `data`, the `side` of a comparison; folders are not parts.
fn parts(data: &[u8], side: &'static str) -> Result<Parts, Error> {
    let not_a_package = |error: zip::result::ZipError| Error::NotAPackage {
        side,
        reason: error.to_string(),
    };
    let mut archive = ZipArchive::new(Cursor::new(data)).map_err(not_a_package)?;
    let mut parts = Parts::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).map_err(not_a_package)?;
        if file.is_dir() {
            continue;
        }
        let name = file.name().map_err(not_a_package)?.into_owned();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(|e| Error::NotAPackage {
            side,
            reason: format!("{name}: {e}"),
        })?;
        parts.insert(name, bytes);
    }
    Ok(parts)
}

/// The first difference of the part `name`, which either package may lack.
fn part(name: &str, expected: Option<&Vec<u8>>, found: Option<&Vec<u8>>) -> Result<Option<Difference>, Error> {
    let difference = |expected: String, found: String| Some(Difference::new(name, String::new(), expected, found));
    let (expected, found) = match (expected, found) {
        (Some(expected), Some(found)) => (expected, found),
        (Some(_), None) => return Ok(difference("the part".into(), "no part".into())),
        (None, _) => return Ok(difference("no part".into(), "the part".into())),
    };
    if expected == found {
        return Ok(None);
    }
    if !is_xml(name) {
        return Ok(difference(
            format!("{} bytes", expected.len()),
            format!("{} other bytes", found.len()),
        ));
    }
    let tree = |data: &[u8], side| {
        xml::parse(data).map_err(|reason| Error::NotXml {
            side,
            part: name.to_owned(),
            reason,
        })
    };
    let mismatch = tree::first_difference(&tree(expected, "expected")?, &tree(found, "found")?);
    Ok(mismatch.map(|m| Difference::new(name, m.at, m.expected, m.found)))
}

/// The ends of the names of XML parts: the parts themselves, relationships, VML drawings, RDF metadata and SVG
/// pictures.
const XML_ENDS: [&str; 5] = [".xml", ".rels", ".vml", ".rdf", ".svg"];

/// Whether the part `name` is XML, by the end of its name in any case (`_rels/.rels` has no extension).
fn is_xml(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    XML_ENDS.iter().any(|end| name.ends_with(end))
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write};

    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    use super::*;

    fn package(parts: &[(&str, &str)]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, content) in parts {
            writer
                .start_file(
                    *name,
                    SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
                )
                .expect("a test package");
            writer.write_all(content.as_bytes()).expect("a test package");
        }
        writer.finish().expect("a test package").into_inner()
    }

    fn differences(expected: &[(&str, &str)], found: &[(&str, &str)]) -> Vec<String> {
        compare(&package(expected), &package(found))
            .expect("a test package")
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn packages_with_the_same_parts_in_another_order_and_form_are_the_same() {
        let expected = [("mimetype", "text"), ("content.xml", r#"<a:d xmlns:a="urn:x"/>"#)];
        let found = [
            ("content.xml", r#"<?xml version="1.0"?><d xmlns="urn:x"></d>"#),
            ("mimetype", "text"),
        ];
        assert_eq!(differences(&expected, &found), Vec::<String>::new());
    }

    #[test]
    fn a_missing_or_extra_part_is_reported() {
        let found = differences(
            &[("a.xml", "<a/>"), ("b.bin", "b")],
            &[("b.bin", "b"), ("c.rels", "<c/>")],
        );
        assert_eq!(
            found,
            [
                "a.xml: expected the part, found no part",
                "c.rels: expected no part, found the part"
            ]
        );
    }

    #[test]
    fn a_part_that_is_not_xml_is_compared_by_its_bytes() {
        let found = differences(&[("media/a.png", "abc")], &[("media/a.png", "abcd")]);
        assert_eq!(found, ["media/a.png: expected 3 bytes, found 4 other bytes"]);
        assert_eq!(
            differences(&[("A.XML", "<a/>")], &[("A.XML", "<a></a>")]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn the_first_difference_of_every_xml_part_is_reported() {
        let expected = [("a.xml", "<a><p>1</p><p>2</p></a>"), ("_rels/.rels", r#"<r t="x"/>"#)];
        let found = [("a.xml", "<a><p>9</p><p>8</p></a>"), ("_rels/.rels", r#"<r t="y"/>"#)];
        let reported = differences(&expected, &found);
        assert_eq!(
            reported,
            [
                r#"_rels/.rels at /r/@t: expected "x", found "y""#,
                r#"a.xml at /a/p[1]/text()[1]: expected text "1", found text "9""#
            ]
        );
    }

    #[test]
    fn folders_of_the_zip_are_not_parts() {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .add_directory("Pictures/", SimpleFileOptions::default())
            .expect("a test package");
        let with_folder = writer.finish().expect("a test package").into_inner();
        assert_eq!(compare(&with_folder, &package(&[])), Ok(Vec::new()));
    }

    #[test]
    fn a_file_that_is_not_a_package_or_has_broken_xml_is_refused() {
        let not_a_package = compare(b"not a zip", &package(&[]));
        assert!(
            matches!(not_a_package, Err(Error::NotAPackage { side: "expected", .. })),
            "{not_a_package:?}"
        );
        let broken = compare(&package(&[("a.xml", "<a/>")]), &package(&[("a.xml", "<a>")]));
        assert!(
            matches!(&broken, Err(Error::NotXml { side: "found", part, .. }) if part == "a.xml"),
            "{broken:?}"
        );
    }

    #[test]
    fn a_part_whose_bytes_do_not_match_its_checksum_is_refused() {
        let mut damaged = package(&[("a.bin", "abcdef")]);
        let at = damaged
            .windows(6)
            .position(|w| w == b"abcdef")
            .expect("the part's bytes, stored");
        damaged[at] = b'x';
        let refused = compare(&package(&[("a.bin", "abcdef")]), &damaged);
        let names_the_part = |reason: &str| reason.starts_with("a.bin: ");
        assert!(
            matches!(&refused, Err(Error::NotAPackage { side: "found", reason }) if names_the_part(reason)),
            "{refused:?}"
        );
    }

    #[test]
    fn the_xml_parts_of_drawings_metadata_and_pictures_are_compared_as_xml() {
        for name in ["xl/drawings/vmlDrawing1.vml", "manifest.rdf", "Pictures/a.svg", "A.XML"] {
            assert_eq!(
                differences(&[(name, "<a b='1' c='2'/>")], &[(name, "<a c='2' b='1'></a>")]),
                Vec::<String>::new()
            );
        }
    }
}

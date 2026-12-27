//! Opening and writing files: made-up ones for each rule, and the golden files of all three formats.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use claudia_office_package::conservation::{self, Finding};
use claudia_office_package::{
    Error, Namespace, PackageWriter, ReadLimits, Unread, UnreadKind, XmlReader, xml_choice, xml_type,
};
use claudia_ooxml::namespaces::CONTENT_TYPES;
use claudia_ooxml::{ContentTypes, OoxmlFile, OoxmlWriter, RelationshipTarget, RelationshipType};

const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const STRICT: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships";
const NOTES: RelationshipType = RelationshipType::office("notes");

fn package(parts: &[(&str, &str)]) -> Vec<u8> {
    let mut writer = PackageWriter::new(Cursor::new(Vec::new()));
    for (name, content) in parts {
        writer.add(name, content.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// A part with relationships: each its id, its type, its target, and what else it has.
fn relationships(all: &[(&str, &str, &str, &str)]) -> String {
    let written = all
        .iter()
        .map(|(id, kind, target, more)| format!("<Relationship Id='{id}' Type='{kind}' Target='{target}' {more}/>"));
    let inside = written.collect::<Vec<_>>().concat();
    format!(
        "<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'>{inside}</Relationships>"
    )
}

fn to_main(target: &str) -> String {
    relationships(&[("rId1", &format!("{OFFICE}/officeDocument"), target, "")])
}

fn open(bytes: &[u8]) -> OoxmlFile<'_> {
    OoxmlFile::open(bytes, ReadLimits::default()).unwrap()
}

fn unread(file: &OoxmlFile<'_>) -> Vec<(UnreadKind, String, String)> {
    let last_word = |unread: &Unread| unread.name.local.rsplit('/').next().unwrap().to_owned();
    let mut found: Vec<_> = file
        .unread()
        .iter()
        .map(|unread| (unread.kind, last_word(unread), unread.raw.clone()))
        .collect();
    found.sort_by(|a, b| (&a.1, &a.2).cmp(&(&b.1, &b.2)));
    found
}

fn relationship(kind: &str, target: &str) -> (UnreadKind, String, String) {
    (UnreadKind::Relationship, kind.to_owned(), target.to_owned())
}

fn part(name: &str) -> (UnreadKind, String, String) {
    (UnreadKind::Part, name.to_owned(), String::new())
}

#[test]
fn the_main_part_is_where_the_package_says() {
    for (target, name) in [
        ("odd/place.xml", "odd/place.xml"),
        ("/odd/place.xml", "odd/place.xml"),
        ("ODD/Place.xml", "odd/place.xml"),
        ("odd\\place.xml", "odd/place.xml"),
        ("odd/my%20place.xml", "odd/my place.xml"),
        ("odd/50%25.xml", "odd/50%25.xml"),
    ] {
        let bytes = package(&[("_rels/.rels", &to_main(target)), (name, "<a/>")]);
        assert_eq!(open(&bytes).main_part(), Some(name), "{target}");
    }
    let strict = relationships(&[("rId1", &format!("{STRICT}/officeDocument"), "a.xml", "")]);
    assert_eq!(
        open(&package(&[("_rels/.rels", &strict), ("a.xml", "<a/>")])).main_part(),
        Some("a.xml")
    );
}

#[test]
fn a_package_without_a_main_part_has_none() {
    assert_eq!(open(&package(&[("a.txt", "a")])).main_part(), None);
    assert_eq!(
        open(&package(&[("_rels/.rels", &to_main("gone.xml"))])).main_part(),
        None
    );
}

#[test]
fn a_part_named_with_backslashes_is_found() {
    let bytes = package(&[("_rels/.rels", &to_main("word/a.xml")), ("word\\a.xml", "<a/>")]);
    assert_eq!(open(&bytes).main_part(), Some("word\\a.xml"));
}

#[test]
fn a_file_whose_names_all_have_backslashes_is_read() {
    let of_main = relationships(&[("n", &format!("{OFFICE}/notes"), "notes.xml", "")]);
    let bytes = package(&[
        ("_rels\\.rels", &to_main("word/a.xml")),
        ("word\\_rels\\a.xml.rels", &of_main),
        ("word\\a.xml", "<a/>"),
        ("word\\notes.xml", "<a/>"),
    ]);
    let file = open(&bytes);
    assert_eq!(file.follow(file.main_part().unwrap(), NOTES), ["word\\notes.xml"]);
}

/// Must not break: E18.10. The key risk of a part that two relationships lead to: its words come in twice.
#[test]
fn must_not_break_a_part_with_two_relationships_is_followed_once() {
    let twice = relationships(&[
        ("a", &format!("{OFFICE}/notes"), "notes.xml", ""),
        ("b", &format!("{STRICT}/notes"), "/notes.xml", ""),
    ]);
    let bytes = package(&[("_rels/.rels", &twice), ("notes.xml", "<a/>")]);
    let file = open(&bytes);
    assert_eq!(file.follow("", NOTES), ["notes.xml"]);
    assert_eq!(unread(&file), [part("notes.xml")], "neither relationship is left over");
}

/// An imported file is untrusted: many links must not take the square of their number.
#[test]
fn many_relationships_are_followed_quickly() {
    const MANY: usize = 30_000;
    let kind = format!("{OFFICE}/hyperlink");
    let ids: Vec<String> = (0..MANY).map(|n| format!("r{n}")).collect();
    let all: Vec<_> = ids
        .iter()
        .map(|id| {
            (
                id.as_str(),
                kind.as_str(),
                "https://example.invalid/",
                "TargetMode='External'",
            )
        })
        .collect();
    let bytes = package(&[("_rels/.rels", &relationships(&all))]);
    let file = open(&bytes);
    assert!(ids.iter().all(|id| file.follow_id("", id).is_some()));
    assert_eq!(file.unread(), []);
}

/// A file with a main part, from which relationships of every kind start.
fn example() -> Vec<u8> {
    let of_main = relationships(&[
        ("n1", &format!("{OFFICE}/notes"), "notes1.xml", ""),
        (
            "n2",
            &format!("{STRICT}/notes"),
            "../word/notes2.xml",
            "TargetMode='Internal'",
        ),
        ("c", &format!("{OFFICE}/chart"), "charts/chart1.xml", ""),
        (
            "l",
            &format!("{OFFICE}/hyperlink"),
            "https://example.invalid/a b",
            "TargetMode='External'",
        ),
        ("g", &format!("{OFFICE}/image"), "gone.png", ""),
    ]);
    let of_chart = relationships(&[("e", &format!("{OFFICE}/package"), "../sheet.xlsx", "")]);
    package(&[
        ("_rels/.rels", &to_main("word/main.xml")),
        ("word/_rels/main.xml.rels", &of_main),
        ("word/charts/_rels/chart1.xml.rels", &of_chart),
        ("word/main.xml", "<a/>"),
        ("word/notes1.xml", "<a/>"),
        ("word/notes2.xml", "<a/>"),
        ("word/charts/chart1.xml", "<a/>"),
        ("word/sheet.xlsx", "a"),
        ("trash/0000.dat", "a"),
    ])
}

fn read(file: &OoxmlFile<'_>, name: &str) {
    let mut xml = XmlReader::new(file.part(name).unwrap());
    let root = xml.root().unwrap();
    assert_eq!(xml.next_child(&root), Ok(None));
    xml.finish().unwrap();
}

/// Must not break: E18.10. The key risk of parts that are found by relationships: one that nobody followed is not
/// mentioned.
#[test]
fn must_not_break_every_relationship_and_part_is_followed_or_unread() {
    let bytes = example();
    let file = open(&bytes);
    // Nothing was asked yet: all there is to say is that there is a main part, and something nothing leads to.
    assert_eq!(
        unread(&file),
        [part("0000.dat"), relationship("officeDocument", "word/main.xml")]
    );

    let main = file.main_part().unwrap().to_owned();
    let outside = "https://example.invalid/a b";
    let beside_main = [
        relationship("chart", "word/charts/chart1.xml"),
        relationship("hyperlink", outside),
        relationship("image", "gone.png"),
    ];
    let mut expected = vec![part("0000.dat"), part("main.xml")];
    expected.extend(beside_main.clone());
    expected.extend([
        relationship("notes", "word/notes1.xml"),
        relationship("notes", "word/notes2.xml"),
    ]);
    expected.sort_by(|a, b| (&a.1, &a.2).cmp(&(&b.1, &b.2)));
    assert_eq!(unread(&file), expected);

    read(&file, &main);
    let notes = file.follow(&main, NOTES);
    assert_eq!(notes, ["word/notes1.xml", "word/notes2.xml"]);
    read(&file, notes[0]);
    // The second was followed, but not read.
    let found = unread(&file);
    assert!(found.contains(&part("notes2.xml")) && !found.contains(&part("notes1.xml")));
    read(&file, notes[1]);

    let nowhere = [RelationshipType::IMAGE, RelationshipType::HYPERLINK];
    assert!(nowhere.iter().all(|other| file.follow(&main, *other).is_empty()));
    assert!(
        unread(&file).contains(&beside_main[2]),
        "what leads to no part stays unread"
    );
    assert_eq!(
        file.follow_id(&main, "l").unwrap().target,
        RelationshipTarget::External(outside.to_owned())
    );
    assert_eq!(
        file.follow_id(&main, "g").unwrap().target,
        RelationshipTarget::Missing("gone.png".to_owned())
    );
    assert!(file.follow_id(&main, "x").is_none());
    assert!(file.follow_id("", "l").is_none(), "an id is one of its part");
    assert_eq!(unread(&file), [part("0000.dat"), beside_main[0].clone()]);
    let chart = file
        .unread()
        .into_iter()
        .find(|unread| unread.kind == UnreadKind::Relationship);
    let chart = chart.unwrap();
    assert_eq!(chart.position.to_string(), "word/main.xml", "where it starts from");
    assert!(RelationshipType::office("chart").is_of(&chart) && !NOTES.is_of(&chart));
    assert!(
        !RelationshipType::named("trash/0000.dat").is_of(&file.unread()[1]),
        "a part is no relationship"
    );
}

#[test]
fn whoever_answers_for_a_part_answers_for_what_only_it_leads_to() {
    let bytes = example();
    let file = open(&bytes);
    let main = file.main_part().unwrap().to_owned();
    read(&file, &main);
    let charts = file.follow(&main, RelationshipType::office("chart"));
    let chart = charts[0];
    assert!(unread(&file).contains(&part("chart1.xml")));
    assert!(unread(&file).contains(&relationship("package", "word/sheet.xlsx")));
    file.answer_for(chart);
    let found = unread(&file);
    assert!(!found.contains(&part("chart1.xml")), "{found:?}");
    assert!(!found.contains(&relationship("package", "word/sheet.xlsx")));
    assert!(!found.contains(&part("sheet.xlsx")));
}

#[test]
fn parts_that_lead_to_each_other_are_no_trap() {
    let to = |target: &str| relationships(&[("r", &format!("{OFFICE}/notes"), target, "")]);
    let bytes = package(&[
        ("_rels/.rels", &to("a.xml")),
        ("_rels/a.xml.rels", &to("b.xml")),
        ("_rels/b.xml.rels", &to("a.xml")),
        ("a.xml", "<a/>"),
        ("b.xml", "<a/>"),
    ]);
    assert_eq!(unread(&open(&bytes)), [relationship("notes", "a.xml")]);
}

#[test]
fn what_an_unread_element_names_can_be_followed_with_it() {
    let bytes = example();
    let file = open(&bytes);
    let main = file.main_part().unwrap();
    let xml = format!(
        "<a xmlns:r='{OFFICE}' xmlns:s='{STRICT}'><b r:link='x' id='n1'><c r:embed='g'/><c s:id='l'/></b>words</a>"
    );
    let mut reader = XmlReader::from_bytes(xml.as_bytes(), main, &ReadLimits::default());
    let root = reader.root().unwrap();
    let whole = reader.capture(root).unwrap();
    let followed = file.follow_all_in(&whole).unwrap();
    let ids: Vec<_> = followed.iter().map(|relationship| relationship.id.as_str()).collect();
    assert_eq!(ids, ["g", "l"]);
    let found = unread(&file);
    assert!(!found.contains(&relationship("image", "gone.png")));
    let drawing = xml.replace("r:embed='g'", "r:id='c'");
    let mut reader = XmlReader::from_bytes(drawing.as_bytes(), main, &ReadLimits::default());
    let root = reader.root().unwrap();
    assert_eq!(file.follow_all_in(&reader.capture(root).unwrap()).unwrap().len(), 2);
    for gone in ["chart1.xml", "sheet.xlsx"] {
        assert!(!unread(&file).contains(&part(gone)), "{gone} belongs to what names it");
    }
    assert!(found.contains(&relationship("notes", "word/notes1.xml")));
    for other in file.unread() {
        assert!(
            file.follow_all_in(&other).unwrap().is_empty(),
            "only an element names any"
        );
    }
}

#[test]
fn what_the_parts_of_a_package_itself_have_that_is_unknown_is_unread() {
    let types = "<Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types' a='1'>\
         <Default Extension='xml' ContentType='application/xml' b='2'/><Override PartName='/a.xml' c='3'/></Types>";
    let main = relationships(&[(
        "rId1",
        &format!("{OFFICE}/officeDocument"),
        "a.xml",
        "d='4' TargetMode='Odd'",
    )])
    .replace("<Relationships ", "<Relationships e='5' ");
    let bytes = package(&[
        ("[Content_Types].xml", types),
        ("_rels/.rels", &main),
        ("a.xml", "<a/>"),
    ]);
    let file = open(&bytes);
    read(&file, file.main_part().unwrap());
    let mut found: Vec<_> = file.unread().iter().map(|unread| unread.raw.clone()).collect();
    found.sort();
    assert_eq!(found, ["1", "2", "3", "4", "5", "Odd"]);
    assert_eq!(file.content_type("b.xml"), Some("application/xml"));
}

#[test]
fn a_damaged_part_of_the_package_itself_is_an_error() {
    let bytes = package(&[("_rels/.rels", "<Relationships")]);
    let damaged = OoxmlFile::open(&bytes, ReadLimits::default());
    assert!(matches!(damaged, Err(Error::Damaged { part: Some(part), .. }) if part == "_rels/.rels"));
    let bytes = package(&[("[content_types].xml", "<Other/>")]);
    let damaged = OoxmlFile::open(&bytes, ReadLimits::default());
    assert!(matches!(damaged, Err(Error::Damaged { .. })), "whatever its case");
    assert!(matches!(
        OoxmlFile::open(b"no zip", ReadLimits::default()),
        Err(Error::NotAPackage)
    ));
}

fn written() -> Vec<u8> {
    let mut file = OoxmlWriter::new(Cursor::new(Vec::new()));
    assert_eq!(format!("{file:?}"), "OoxmlWriter");
    file.start_part("word/main.xml", "text/main")
        .unwrap()
        .write_all(b"<a/>")
        .unwrap();
    file.start_part("word/notes.xml", "text/notes")
        .unwrap()
        .write_all(b"<a/>")
        .unwrap();
    file.start_part("other/a.xml", "text/other")
        .unwrap()
        .write_all(b"<a/>")
        .unwrap();
    assert_eq!(file.relate("", RelationshipType::MAIN_PART, "word/main.xml"), "rId1");
    assert_eq!(file.relate("word/main.xml", NOTES, "word/notes.xml"), "rId1");
    assert_eq!(file.relate("word/main.xml", NOTES, "other/a.xml"), "rId2");
    file.finish().unwrap().into_inner()
}

#[test]
fn a_written_file_is_read_back() {
    let bytes = written();
    assert_eq!(bytes, written(), "the same bytes every time");
    let file = open(&bytes);
    let main = file.main_part().unwrap();
    assert_eq!(main, "word/main.xml");
    assert_eq!(file.content_type(main), Some("text/main"));
    assert_eq!(
        file.content_type("_rels/.rels"),
        Some("application/vnd.openxmlformats-package.relationships+xml")
    );
    assert_eq!(file.follow(main, NOTES), ["word/notes.xml", "other/a.xml"]);
    let second = file.follow_id(main, "rId2").unwrap();
    assert_eq!(second.target.part(), Some("other/a.xml"), "by the id it was given");
    let content = |name: &str| {
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut file.part(name).unwrap(), &mut bytes).unwrap();
        String::from_utf8(bytes).unwrap()
    };
    let of_main = content("word/_rels/main.xml.rels");
    assert!(
        of_main.contains("Target=\"notes.xml\"") && of_main.contains("Target=\"/other/a.xml\""),
        "{of_main}"
    );
}

/// The golden files of one format, exports too.
fn golden(format: &str) -> Vec<PathBuf> {
    fn collect(folder: &Path, found: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect(&path, found);
            } else {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    collect(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/golden")
            .join(format),
        &mut found,
    );
    assert!(found.len() >= 10, "{format}: {}", found.len());
    found
}

const SHEET: Namespace = Namespace::new("", "http://schemas.openxmlformats.org/spreadsheetml/2006/main");
const SLIDE: Namespace = Namespace::new("p", "http://schemas.openxmlformats.org/presentationml/2006/main");
const WORD: Namespace = Namespace::new("w", "http://schemas.openxmlformats.org/wordprocessingml/2006/main");

xml_type! {
    /// A main part of any format, with what it has unread.
    pub struct MainPart {} streams MainItem {}
}
xml_choice! {
    /// Nothing is known.
    pub enum MainItem {}
}

/// For each format: its main part is found, every relationship inside the package leads to a part, and one format's
/// first own part is reached from there.
#[test]
fn the_golden_files_of_all_three_formats_are_followed_to_their_main_parts() {
    for (format, namespace, root, content_type, next) in [
        ("docx", WORD, "document", "wordprocessingml.document.main+xml", "styles"),
        ("xlsx", SHEET, "workbook", "spreadsheetml.sheet.main+xml", "worksheet"),
        (
            "pptx",
            SLIDE,
            "presentation",
            "presentationml.presentation.main+xml",
            "slide",
        ),
    ] {
        for path in golden(format) {
            let bytes = fs::read(&path).unwrap();
            let file = open(&bytes);
            let shown = path.display();
            let main = file.main_part().unwrap_or_else(|| panic!("{shown}: no main part"));
            let found = file.content_type(main).unwrap();
            assert!(found.ends_with(content_type), "{shown}: {found}");

            let mut xml = XmlReader::new(file.part(main).unwrap());
            let mut part = xml.stream_root::<MainPart>(&namespace, root).unwrap();
            while part.next(&mut xml).unwrap().is_some() {}
            xml.finish().unwrap();

            let targets = file.follow(main, RelationshipType::office(next));
            assert!(!targets.is_empty(), "{shown}: no {next}");
            for name in targets {
                assert!(file.content_type(name).is_some(), "{shown}: {name}");
            }
            for unread in file.unread() {
                assert!(
                    unread.kind != UnreadKind::Part || file.content_type(&unread.name.local).is_some(),
                    "{shown}: {unread:?}"
                );
                assert_ne!(unread.kind, UnreadKind::Attribute, "{shown}: {unread:?}");
            }
        }
    }
}

#[test]
fn nothing_is_lost_of_the_content_types_and_relationships_of_the_golden_files() {
    let mut checked = 0;
    for path in ["docx", "xlsx", "pptx"].into_iter().flat_map(golden) {
        let bytes = fs::read(&path).unwrap();
        let package = claudia_office_package::Package::open(&bytes, ReadLimits::default()).unwrap();
        let types = package.read_part(ContentTypes::PART).unwrap();
        let lost = conservation::check::<ContentTypes>(&types, (&CONTENT_TYPES, "Types"), &[CONTENT_TYPES]).unwrap();
        // Two lists for two kinds of element that have no order between them: a file may mix them.
        let lost: Vec<_> = lost
            .iter()
            .filter(|finding| !matches!(finding, Finding::Reordered { .. } | Finding::BlankDropped { .. }))
            .collect();
        assert!(lost.is_empty(), "{}: {lost:?}", path.display());
        checked += 1;
    }
    assert!(checked >= 48, "{checked}");
}

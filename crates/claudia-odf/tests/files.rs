//! Which file is which, and what of its parts is known: small packages made for each test.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

use std::io::Cursor;

use claudia_odf::{BesideTheContent, Block, OdfFile, OdfKind, OpenError, ParagraphItem, Shape, ShownInFrame, TextFile};
use claudia_office_package::{Error, Limit, Package, PackageWriter, ReadLimits};

const DECLARED: &str = "xmlns:office='urn:oasis:names:tc:opendocument:xmlns:office:1.0' \
    xmlns:text='urn:oasis:names:tc:opendocument:xmlns:text:1.0' \
    xmlns:draw='urn:oasis:names:tc:opendocument:xmlns:drawing:1.0' \
    xmlns:xlink='http://www.w3.org/1999/xlink' xmlns:math='http://www.w3.org/1998/Math/MathML'";
const TEXT: &str = "application/vnd.oasis.opendocument.text";

fn content(kind: &str, inside: &str) -> String {
    format!(
        "<office:document-content {DECLARED}><office:automatic-styles/><office:body><office:{kind}>{inside}</office:{kind}>\
         </office:body></office:document-content>"
    )
}

fn manifest(entries: &str) -> String {
    let namespace = "urn:oasis:names:tc:opendocument:xmlns:manifest:1.0";
    format!("<m:manifest xmlns:m='{namespace}'>{entries}</m:manifest>")
}

fn entry(path: &str, media_type: &str) -> String {
    format!("<m:file-entry m:full-path='{path}' m:media-type='{media_type}'/>")
}

fn package(parts: &[(&str, &str)]) -> Vec<u8> {
    let mut package = PackageWriter::new(Cursor::new(Vec::new()));
    for (name, content) in parts {
        package.add(name, content.as_bytes()).unwrap();
    }
    package.finish().unwrap().into_inner()
}

fn opened(parts: &[(&str, &str)]) -> Result<(OdfKind, bool), OpenError> {
    let bytes = package(parts);
    OdfFile::open(&bytes, ReadLimits::default()).map(|file| (file.kind(), file.is_template()))
}

#[test]
fn the_content_says_the_kind_and_the_type_only_whether_it_is_a_template() {
    let kinds = [
        ("text", OdfKind::Text, "a text"),
        ("spreadsheet", OdfKind::Spreadsheet, "a spreadsheet"),
        ("presentation", OdfKind::Presentation, "a presentation"),
        ("drawing", OdfKind::Drawing, "a drawing"),
        ("chart", OdfKind::Chart, "a chart"),
        ("image", OdfKind::Image, "a picture"),
        ("database", OdfKind::Database, "a database"),
    ];
    for (name, kind, words) in kinds {
        assert_eq!(opened(&[("content.xml", &content(name, ""))]), Ok((kind, false)));
        assert_eq!(kind.to_string(), words);
        // Whatever the type says.
        let parts = [
            ("mimetype", "application/vnd.oasis.opendocument.graphics-template"),
            ("content.xml", &content(name, "")),
        ];
        assert_eq!(opened(&parts), Ok((kind, true)));
    }
    let formula = "<math xmlns='http://www.w3.org/1998/Math/MathML'/>";
    assert_eq!(opened(&[("content.xml", formula)]), Ok((OdfKind::Formula, false)));
    assert_eq!(OdfKind::Formula.to_string(), "a formula");
    // Without a type of its own, the manifest says it.
    let listed = manifest(&entry("/", &format!("{TEXT}-template")));
    let parts = [("content.xml", content("text", "")), ("META-INF/manifest.xml", listed)];
    assert_eq!(
        opened(&[(parts[0].0, &parts[0].1), (parts[1].0, &parts[1].1)]),
        Ok((OdfKind::Text, true))
    );
}

#[test]
fn a_media_type_is_known_with_its_templates_and_no_other() {
    let start = "application/vnd.oasis.opendocument.";
    let known = [
        ("text", OdfKind::Text),
        ("text-master", OdfKind::Text),
        ("text-web", OdfKind::Text),
        ("text-template", OdfKind::Text),
        ("spreadsheet", OdfKind::Spreadsheet),
        ("presentation-template", OdfKind::Presentation),
        ("graphics", OdfKind::Drawing),
        ("chart", OdfKind::Chart),
        ("formula", OdfKind::Formula),
        ("image", OdfKind::Image),
        ("base", OdfKind::Database),
    ];
    for (name, kind) in known {
        assert_eq!(
            OdfKind::of_media_type(&format!("{start}{name}\n")),
            Some(kind),
            "{name}"
        );
    }
    for unknown in [
        "text/plain",
        "application/epub+zip",
        "application/vnd.oasis.opendocument.film",
        "",
    ] {
        assert_eq!(OdfKind::of_media_type(unknown), None, "{unknown}");
    }
}

#[test]
fn a_package_of_another_program_is_no_opendocument_file() {
    let others: [&[(&str, &str)]; 5] = [
        &[("word/document.xml", "<w/>")],
        &[("mimetype", "application/epub+zip"), ("content.xml", "<package/>")],
        &[("content.xml", "not XML")],
        &[(
            "content.xml",
            "<office:document-content xmlns:office='http://openoffice.org/2000/office'/>",
        )],
        &[("content.xml", &content("something", ""))],
    ];
    for parts in others {
        assert_eq!(opened(parts), Err(OpenError::NotAnOdfFile), "{parts:?}");
    }
}

#[test]
fn an_opendocument_file_without_its_content_is_damaged() {
    let broken: [&[(&str, &str)]; 3] = [
        &[("mimetype", TEXT)],
        &[("mimetype", TEXT), ("content.xml", "<office")],
        &[("mimetype", TEXT), ("content.xml", "<something/>")],
    ];
    for parts in broken {
        let error = opened(parts).unwrap_err();
        assert!(
            matches!(error, OpenError::Unreadable(Error::Damaged { .. })),
            "{parts:?}: {error}"
        );
    }
}

#[test]
fn a_limit_is_said_for_a_file_that_does_not_say_its_kind_too() {
    let bytes = package(&[("content.xml", &content("text", ""))]);
    let limits = ReadLimits {
        depth: 1,
        ..ReadLimits::default()
    };
    assert_eq!(
        OdfFile::open(&bytes, limits).map(drop),
        Err(OpenError::Unreadable(Error::TooLarge(Limit::Depth)))
    );
}

#[test]
fn a_flat_file_is_known_by_its_type_or_its_content() {
    let flat = |attributes: &str, kind: &str| {
        format!(
            "\u{FEFF}\n<office:document {DECLARED} {attributes}><office:meta/><office:body><office:{kind}/></office:body></office:document>"
        )
    };
    let open = |file: &str| OdfFile::open(file.as_bytes(), ReadLimits::default()).map(drop);
    let typed = "office:mimetype='application/vnd.oasis.opendocument.spreadsheet'";
    assert_eq!(
        open(&flat(typed, "text")[3..]),
        Err(OpenError::Flat(OdfKind::Spreadsheet))
    );
    assert_eq!(
        open(&flat("", "presentation")),
        Err(OpenError::Flat(OdfKind::Presentation))
    );
    assert_eq!(open("<html/>"), Err(OpenError::NotAnOdfFile));
    assert_eq!(open("Dear Ben,"), Err(OpenError::NotAnOdfFile));
    assert_eq!(open("<office"), Err(OpenError::NotAnOdfFile));
}

#[test]
fn a_password_is_on_the_file_only_when_its_text_or_its_styles_have_one() {
    let encrypted = |path: &str| {
        let entry = format!("<m:file-entry m:full-path='{path}'><m:encryption-data/></m:file-entry>");
        let bytes = package(&[
            ("content.xml", &content("text", "")),
            ("META-INF/manifest.xml", &manifest(&entry)),
        ]);
        OdfFile::open(&bytes, ReadLimits::default()).map(drop)
    };
    for path in ["content.xml", "styles.xml", "encrypted-package"] {
        assert_eq!(
            encrypted(path),
            Err(OpenError::Unreadable(Error::PasswordProtected)),
            "{path}"
        );
    }
    assert_eq!(encrypted("Basic/Standard/Module1.xml"), Ok(()));
}

#[test]
fn why_a_file_cannot_be_opened_can_be_said() {
    let said = [
        (OpenError::NotAnOdfFile, "the file is not an OpenDocument file"),
        (
            OpenError::OtherKind(OdfKind::Chart),
            "the file is an OpenDocument file of another kind: a chart",
        ),
        (
            OpenError::Flat(OdfKind::Text),
            "the file is an OpenDocument file in a single XML file: a text",
        ),
        (OpenError::Unreadable(Error::Stopped), "reading was stopped"),
    ];
    for (error, words) in said {
        assert_eq!(error.to_string(), words);
    }
}

fn beside(parts: &[&str]) -> (BesideTheContent, Vec<String>) {
    let text = content("text", "");
    let mut all = vec![("content.xml", text.as_str())];
    all.extend(parts.iter().map(|part| (*part, "<a xmlns='urn:a'><b/></a>")));
    let bytes = package(&all);
    let file = TextFile::open(&bytes, ReadLimits::default()).unwrap();
    let beside = file.beside_the_text().unwrap();
    let unread = file
        .unread()
        .into_iter()
        .map(|part| part.name.local)
        .filter(|name| name != "content.xml");
    (beside, unread.collect())
}

#[test]
fn macros_signatures_and_versions_are_told_from_what_programs_always_write() {
    let empty = [
        "Basic/Standard/script-lb.xml",
        "Basic/script-lc.xml",
        "Dialogs/dialog-lc.xml",
        "Other/x.xml",
    ];
    let (nothing, unread) = beside(&empty);
    assert_eq!(
        (nothing, unread.as_slice()),
        (BesideTheContent::default(), empty.map(String::from).as_slice())
    );
    let everything = [
        "Basic/Standard/Module1.xml",
        "Basic/script-lc.xml",
        "Dialogs/Standard/Dialog1.xml",
        "META-INF/documentsignatures.xml",
        "META-INF/macrosignatures.xml",
        "Scripts/python/hello.py",
        "VersionList.xml",
        "Versions/Version1",
    ];
    let known = BesideTheContent {
        macros: 3,
        signatures: 2,
        earlier_versions: 1,
    };
    assert_eq!(beside(&everything), (known, Vec::new()));
    // A list of versions alone, and other files about the package, are nothing known.
    let (nothing, unread) = beside(&["META-INF/other.xml", "VersionList.xml"]);
    assert_eq!((nothing, unread.len()), (BesideTheContent::default(), 2));
}

#[test]
fn a_list_of_signatures_without_any_is_no_signature() {
    let bytes = package(&[
        ("content.xml", &content("text", "")),
        ("META-INF/documentsignatures.xml", "<a> </a>"),
    ]);
    let file = OdfFile::open(&bytes, ReadLimits::default()).unwrap();
    assert_eq!(file.beside_the_content().unwrap(), BesideTheContent::default());
    let unread: Vec<_> = file.unread().into_iter().map(|part| part.name.local).collect();
    assert_eq!(unread, ["META-INF/documentsignatures.xml", "content.xml"]);
}

/// What each frame of a text shows, and which parts nobody answered for.
fn shown(frames: &str, parts: &[(&str, &str)]) -> (Vec<String>, Vec<String>) {
    let text = content("text", &format!("<text:p>{frames}</text:p>"));
    let mut all = vec![("content.xml", text.as_str())];
    all.extend(parts);
    let bytes = package(&all);
    let file = TextFile::open(&bytes, ReadLimits::default()).unwrap();
    let mut body = file.read_body().unwrap();
    let Some(Block::Paragraph(paragraph)) = body.next_block().unwrap() else {
        unreachable!("a paragraph")
    };
    let shown = paragraph.items.iter().map(|item| match item {
        ParagraphItem::Shape(Shape::Frame(frame)) => match file.shown_in(frame).unwrap() {
            ShownInFrame::Object(kind) => kind.to_string(),
            ShownInFrame::Picture(_) => "a picture on its own".to_owned(),
            other => format!("{other:?}"),
        },
        other => format!("{other:?}"),
    });
    let shown = shown.collect();
    assert_eq!(body.next_block().unwrap(), None);
    body.finish().unwrap();
    (shown, file.unread().into_iter().map(|part| part.name.local).collect())
}

#[test]
fn a_frame_shows_the_first_of_its_forms_and_answers_for_all() {
    let listed = manifest(&entry("Object 1/", "application/vnd.oasis.opendocument.chart"));
    let frames =
        "<draw:frame><draw:object xlink:href='./Object%201'/><draw:image xlink:href='Replacement'/></draw:frame>";
    let parts = [
        ("Object 1/content.xml", "<x/>"),
        ("Object 1/styles.xml", "<x/>"),
        ("Replacement", ""),
        ("META-INF/manifest.xml", &listed),
    ];
    assert_eq!(shown(frames, &parts), (vec!["a chart".to_owned()], Vec::new()));
    let pictures = "<draw:frame><draw:image xlink:href='a.svg'/><draw:object xlink:href='Object 1'/></draw:frame>";
    assert_eq!(
        shown(pictures, &parts),
        (vec!["a picture on its own".to_owned()], vec!["Replacement".to_owned()])
    );
}

#[test]
fn an_object_is_known_by_its_content_when_nobody_lists_it() {
    let frame = "<draw:frame><draw:object xlink:href='Object 1/'/></draw:frame>";
    let of = |part: &str| shown(frame, &[("Object 1/content.xml", part)]).0;
    assert_eq!(of(&content("spreadsheet", "")), ["a spreadsheet"]);
    assert_eq!(of("<something/>"), ["OtherProgram"]);
    let formula = "<math xmlns='http://www.w3.org/1998/Math/MathML'><mi>x</mi></math>";
    assert_eq!(of(formula), ["Formula(\"x\")"]);
    // Somewhere else, or nowhere.
    let outside = "<draw:frame><draw:object xlink:href='https://example.invalid/'/></draw:frame>\
        <draw:frame><draw:object/></draw:frame><draw:frame><draw:object-ole xlink:href='%zz'/></draw:frame><draw:frame/>";
    assert_eq!(
        shown(outside, &[]).0,
        ["OtherProgram", "OtherProgram", "OtherProgram", "Nothing"]
    );
}

#[test]
fn a_formula_is_read_where_it_stands_and_one_without_content_is_empty() {
    let here = "<draw:frame><draw:object><math:math><math:mn>7</math:mn></math:math></draw:object></draw:frame>";
    assert_eq!(shown(here, &[]).0, ["Formula(\"7\")"]);
    let listed = manifest(&entry("Object 1/", "application/vnd.oasis.opendocument.formula"));
    let frame = "<draw:frame><draw:object xlink:href='./Object 1'/></draw:frame>";
    let parts = [
        ("Object 1/settings.xml", "<x/>"),
        ("META-INF/manifest.xml", listed.as_str()),
    ];
    assert_eq!(shown(frame, &parts), (vec!["Formula(\"\")".to_owned()], Vec::new()));
    let parts = [
        ("Object 1/content.xml", "<x>9</x>"),
        ("META-INF/manifest.xml", listed.as_str()),
    ];
    assert_eq!(shown(frame, &parts).0, ["Formula(\"\")"]);
}

#[test]
fn a_picture_that_was_taken_out_belongs_to_the_change() {
    let change = "<text:tracked-changes><text:changed-region text:id='c'><text:deletion><text:p><draw:frame>\
        <draw:image xlink:href='Pictures/gone%20one.png'/></draw:frame></text:p></text:deletion></text:changed-region>\
        </text:tracked-changes><text:p><draw:frame><draw:image xlink:href='Pictures/kept.png'/></draw:frame></text:p>";
    let text = content("text", change);
    let parts = [
        ("content.xml", text.as_str()),
        ("Pictures/gone one.png", ""),
        ("Pictures/kept.png", ""),
    ];
    let bytes = package(&parts);
    let file = TextFile::open(&bytes, ReadLimits::default()).unwrap();
    let mut body = file.read_body().unwrap();
    while body.next_block().unwrap().is_some() {}
    body.finish().unwrap();
    // Nobody asked what the other frame shows.
    let unread: Vec<_> = file.unread().into_iter().map(|part| part.name.local).collect();
    assert_eq!(unread, ["Pictures/kept.png"]);
}

#[test]
fn looking_into_a_part_does_not_make_it_read() {
    let bytes = package(&[("mimetype", TEXT), ("content.xml", &content("text", "<text:p/>"))]);
    let file = TextFile::open(&bytes, ReadLimits::default()).unwrap();
    assert_eq!(file.unread().len(), 1);
    let mut body = file.read_body().unwrap();
    assert_eq!(body.next_block().unwrap().map(|_| ()), Some(()));
    assert_eq!(file.unread().len(), 1);
    body.finish().unwrap();
    assert_eq!(file.unread(), [] as [claudia_office_package::Unread; 0]);
    // A file without styles has none.
    assert!(file.styles().unwrap().styles.named.is_none());
}

/// Four times what may be held at a time.
fn small_limit() -> ReadLimits {
    ReadLimits {
        held: 1 << 14,
        ..ReadLimits::default()
    }
}

#[test]
fn a_type_without_end_is_not_held() {
    let long = TEXT.to_owned() + &" ".repeat(1 << 16);
    let bytes = package(&[("mimetype", &long), ("content.xml", &content("text", ""))]);
    let file = TextFile::open(&bytes, ReadLimits::default()).unwrap();
    // Nobody read it to its end, and so it is named.
    assert!(file.unread().iter().any(|part| part.name.local == "mimetype"));
}

#[test]
fn what_stands_before_the_content_is_held_to_the_limit() {
    let long = "a".repeat(1 << 16);
    let before = content("text", "").replace("<office:automatic-styles/>", &format!("<x>{long}</x>"));
    let bytes = package(&[("mimetype", TEXT), ("content.xml", &before)]);
    let refused = Err(OpenError::Unreadable(Error::TooLarge(Limit::Held)));
    assert_eq!(OdfFile::open(&bytes, small_limit()).map(drop), refused);
    // Many small things are let go one after the other, also before the text.
    let many = "<x><y/></x>".repeat(5_000);
    let before = content("text", "").replace("<office:automatic-styles/>", &many);
    let bytes = package(&[("mimetype", TEXT), ("content.xml", &before)]);
    assert_eq!(OdfFile::open(&bytes, small_limit()).map(drop), Ok(()));
}

#[test]
fn a_manifest_of_another_program_does_not_make_a_file_damaged() {
    let foreign = ("META-INF/manifest.xml", "<something/>");
    assert_eq!(opened(&[foreign]), Err(OpenError::NotAnOdfFile));
    let error = opened(&[("mimetype", TEXT), foreign]).unwrap_err();
    assert!(matches!(error, OpenError::Unreadable(Error::Damaged { .. })), "{error}");
}

#[test]
fn words_in_a_frame_count_before_a_picture_of_them() {
    let text = "<draw:text-box><text:p>Meet me</text:p></draw:text-box>";
    for before in ["<draw:image/>", "<draw:object/>", ""] {
        let frame = format!("<draw:frame>{before}{text}<draw:image/></draw:frame>");
        let shown = shown(&frame, &[]).0.remove(0);
        assert!(shown.starts_with("TextBox") && shown.contains("Meet me"), "{shown}");
    }
}

/// Quick, though every frame has to find its picture among all parts.
#[test]
fn many_frames_find_their_parts_among_many() {
    let names: Vec<String> = (0..3_000).map(|number| format!("Pictures/{number}.png")).collect();
    let frames: Vec<_> = names
        .iter()
        .map(|name| format!("<draw:frame><draw:image xlink:href='{name}'/></draw:frame>"))
        .collect();
    let parts: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), "")).collect();
    let (shown, unread) = shown(&frames.concat(), &parts);
    assert_eq!((shown.len(), unread), (3_000, Vec::new()));
}

#[test]
fn whoever_keeps_all_paragraphs_is_held_to_the_limit_for_them_together() {
    let bytes = package(&[("content.xml", &content("text", &"<text:p>words</text:p>".repeat(500)))]);
    let file = TextFile::open(&bytes, small_limit()).unwrap();
    let last = |mut body: claudia_odf::BodyReader<'_>| {
        let mut blocks = std::iter::from_fn(|| body.next_block().transpose());
        blocks.find_map(Result::err)
    };
    assert_eq!(last(file.read_body().unwrap()), None);
    assert_eq!(
        last(file.read_body_to_keep().unwrap()),
        Some(Error::TooLarge(Limit::Held))
    );
}

#[test]
fn everything_in_a_deletion_belongs_to_the_change_and_nothing_beside_it() {
    let picture = |name: &str| format!("<text:p><draw:frame><draw:image xlink:href='{name}'/></draw:frame></text:p>");
    let change = format!(
        "<text:tracked-changes><text:changed-region text:id='c'><text:deletion>{}{}</text:deletion></text:changed-region>\
         </text:tracked-changes>",
        picture("a.png"),
        picture("b.png")
    );
    let text = content("text", &change);
    let parts = [
        ("content.xml", text.as_str()),
        ("a.png", ""),
        ("a.png.old", ""),
        ("b.png", ""),
    ];
    let bytes = package(&parts);
    let file = TextFile::open(&bytes, ReadLimits::default()).unwrap();
    file.read_body().unwrap();
    let unread: Vec<_> = file.unread().into_iter().map(|part| part.name.local).collect();
    assert_eq!(unread, ["a.png.old", "content.xml"]);
}

/// Some programs put a password on the zip. Nobody can say what is in it.
#[test]
fn a_zip_with_a_password_is_protected() {
    let mut bytes = package(&[("content.xml", &content("text", ""))]);
    for (signature, flags) in [(b"PK\x03\x04", 6), (b"PK\x01\x02", 8)] {
        let start = bytes.windows(4).position(|window| window == signature).unwrap();
        bytes[start + flags] |= 1;
    }
    let error = OdfFile::open(&bytes, ReadLimits::default()).map(drop);
    assert_eq!(error, Err(OpenError::Unreadable(Error::PasswordProtected)));
}

#[test]
fn a_new_file_lists_what_each_part_is() {
    let mut file = claudia_odf::OdfWriter::new(Cursor::new(Vec::new()), TEXT).unwrap();
    assert_eq!(format!("{file:?}"), "OdfWriter");
    file.start_part("a.png", "image/png").unwrap();
    let bytes = file.finish().unwrap().into_inner();
    let manifest = Package::open(&bytes, ReadLimits::default())
        .unwrap()
        .read_part("META-INF/manifest.xml")
        .unwrap();
    let manifest = String::from_utf8(manifest).unwrap();
    for listed in [("/", TEXT), ("a.png", "image/png")] {
        let entry = format!(
            "manifest:full-path=\"{}\" manifest:media-type=\"{}\"",
            listed.0, listed.1
        );
        assert!(manifest.contains(&entry), "{manifest}");
    }
}

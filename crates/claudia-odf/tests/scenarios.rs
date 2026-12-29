//! The files of the agreed scenarios (`doc/specs/e18-10/opendocument.feature`), as far as this library knows of them.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

mod folders;
mod reading;

use std::sync::atomic::{AtomicUsize, Ordering};

use claudia_odf::{OdfKind, OpenError, TextFile};
use claudia_office_package::{Error, Limit, ReadLimits, StopSignal, UnreadKind};
use reading::{Read, read};

/// A file of `tests/office/odt`.
fn office_file(name: &str) -> Vec<u8> {
    let path = folders::folder("tests/office/odt").join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn read_file(name: &str) -> Read {
    read(&office_file(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn why_not(name: &str) -> OpenError {
    read(&office_file(name)).expect_err(name)
}

#[test]
fn a_letter_with_two_footnotes() {
    let read = read_file("report.odt");
    assert_eq!(read.lines, ["One.", "Two.", "Three."]);
    assert_eq!(read.notes, [["The first note."], ["The second note."]]);
    assert_eq!(read_file("endnotes.odt").notes, [["At the end."]]);
}

#[test]
fn a_plain_letter_from_libreoffice_looks_like_nothing_special() {
    let plain = read_file("letter.odt");
    assert_eq!(plain.lines, ["Dear Ben,", "thank you for the bread.", "", "Ana"]);
    let read = read_file("letter-of-libreoffice.odt");
    assert_eq!(read.lines, ["Dear Ben,", "", "thank  you for the bread.", "Ana"]);
    assert_eq!((read.looks, read.page_breaks, read.beside.macros), (0, 0, 0));
    let mut unread: Vec<_> = read.unread.iter().map(|unread| unread.name.local.as_str()).collect();
    unread.sort_unstable();
    // Each by its name, for the caller to say that it is harmless.
    let expected = [
        "Basic/script-lc.xml",
        "Thumbnails/thumbnail.png",
        "manifest.rdf",
        "meta.xml",
        "sequence-decls",
        "settings.xml",
    ];
    assert_eq!(
        unread
            .iter()
            .filter(|name| **name != "font-face-decls" && **name != "version")
            .copied()
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn each_kind_of_thing_is_known_for_what_it_is() {
    let table = read_file("table-of-bread.odt");
    assert_eq!(
        (table.tables, table.lines.as_slice()),
        (1, ["Bread", "2", "Milk", "1", ""].map(String::from).as_slice())
    );
    let nested = read_file("nested-table.odt");
    assert_eq!(
        (nested.tables, nested.lines.as_slice()),
        (2, ["Outer", "Inner", "After inner", ""].map(String::from).as_slice())
    );
    let boxes = read_file("words-in-text-box.odt");
    assert_eq!(boxes.lines, ["Before the box.After the box."]);
    assert_eq!(boxes.boxes, [["Meet me at noon"], ["In a shape"]]);
    let comment = read_file("comment-header-footer.odt");
    assert_eq!(comment.lines, ["The text"]);
    assert_eq!(comment.comments, [["Really?"]]);
    assert_eq!(comment.margins, [["Draft"], ["Page 1"]]);
    assert_eq!(read_file("comments-header-table.odt").comments.len(), 3);
    let link = read_file("link.odt");
    assert_eq!(link.lines, ["To a link."]);
    assert_eq!(link.links, ["https://example.invalid/bread"]);
}

#[test]
fn a_heading_bold_words_and_a_list_have_a_look() {
    let read = read_file("look.odt");
    assert_eq!(read.lines, ["Shopping", "Buy today:", "Bread", "Milk"]);
    assert_eq!(read.looks, 2);
}

#[test]
fn page_breaks_and_columns_are_known() {
    let read = read_file("pages.odt");
    assert_eq!(read.lines, ["First page.", "Second page.", "In two columns."]);
    assert_eq!((read.page_breaks, read.looks), (2, 0));
}

#[test]
fn fields_read_as_they_do_now_and_their_code_is_no_words() {
    let read = read_file("fields.odt");
    let lines = [
        "Page 7 of 9",
        "Today is 1 December, Ben.",
        "It is so.",
        "Contents",
        "First chapter\t1",
        "Second chapter\t2",
        "Colour: green",
        "An entry for the index.",
        "Figure 1, Bakery",
        "Cited (Knuth).",
    ];
    assert_eq!(read.lines, lines);
    assert_eq!(read.codes, ["ADDIN code"]);
    let fields = [
        "PageNumber",
        "PageCount",
        "Date",
        "AuthorName",
        "ConditionalText",
        "Index",
        "Sequence",
        "UserDefined",
        "UNHANDLED",
    ];
    assert_eq!(read.fields, fields);
    assert_eq!(read.form_fields, ["FORMDROPDOWN"]);
}

#[test]
fn form_fields_keep_what_somebody_filled_in() {
    let read = read_file("form-fields.odt");
    let lines = [
        "When? Meet me at noon",
        "Old: as before",
        "Done ",
        "Name: Ben",
        "M",
        "<Your town>",
        "",
    ];
    assert_eq!(read.lines, lines);
    let fields = [
        "FORMTEXT",
        "FORMTEXT",
        "FORMCHECKBOX",
        "",
        "",
        "",
        "control1",
        "control2",
    ];
    assert_eq!(read.form_fields, fields);
    let controls = read_file("content-controls.odt");
    assert_eq!(controls.lines, ["Around a run.", "Click here to enter text.", "☒ done"]);
    assert_eq!(controls.form_fields, ["Title", "", ""]);
}

#[test]
fn hidden_words_are_known_and_kept() {
    let read = read_file("hidden.odt");
    let hidden = [
        "not seen ",
        "All hidden",
        "Hidden by its named style",
        "In a hidden section",
        "Hidden for now",
        "told nobody",
    ];
    assert_eq!(read.hidden, hidden);
    assert_eq!(read.lines[0], "Seen not seen but this");
    assert_eq!(read.lines[5], "Shown for now");
    assert_eq!(read.lines[6], "Field");
}

#[test]
fn words_with_others_above_them_and_blocks_within_blocks() {
    assert_eq!(read_file("ruby.odt").lines, ["Read 漢字 aloud."]);
    let read = read_file("sections-and-lists.odt");
    let lines = [
        "Before.",
        "In two sections",
        "Above the list",
        "Outer",
        "Deeper",
        "Numbered",
        "After.",
    ];
    assert_eq!(read.lines, lines);
}

#[test]
fn words_inside_something_unknown_are_found_and_the_thing_is_named() {
    let read = read_file("something-unknown.odt");
    assert_eq!(read.lines, ["Before.", "Words in a gadget", "xyz", "Loose words"]);
    let gadgets = read.unread.iter().filter(|unread| unread.name.local == "gadget");
    assert_eq!(gadgets.count(), 3);
}

#[test]
fn blanks_count_as_libreoffice_counts_them() {
    let read = read_file("special-characters.odt");
    let lines = [
        "no\u{2011}break, soft\u{AD}hyphen,\ttab,\nline, \u{1F35E}",
        "not kept  kept ",
        "   three, a line",
        "one blank only here",
        "Next page mark",
        "\u{F04A}",
        "laid out",
    ];
    assert_eq!(read.lines, lines);
}

#[test]
fn a_picture_a_drawing_and_an_object_are_each_one_thing() {
    let read = read_file("drawings.odt");
    // Two forms of one picture, and another within a link.
    assert_eq!((read.pictures, read.drawings), (2, 4));
    assert_eq!(read.boxes, [["In a group"], ["Big and curved"]]);
    let is_picture = |name: &str| name.starts_with("Pictures/");
    assert!(!read.unread.iter().any(|unread| is_picture(&unread.name.local)));

    let read = read_file("objects.odt");
    assert_eq!(read.lines[0], "A formula: (a+b)/2");
    assert_eq!(read.objects, ["a chart", "a spreadsheet", "another program"]);
    let parts = read.unread.iter().filter(|unread| unread.kind == UnreadKind::Part);
    assert_eq!(parts.count(), 0);
}

/// Must not break: E18.10. The key risk of reading `OpenDocument` texts: words that somebody deleted stand as ordinary
/// paragraphs in the file, and come in as words of the text.
#[test]
fn must_not_break_deleted_words_are_counted_and_never_read_as_text() {
    let read = read_file("tracked-changes.odt");
    let lines = [
        "Say new words.",
        "First half, second half.",
        "stays",
        "moved",
        "now bold",
        "new row",
        "Kept, all of it.",
        "End.",
    ];
    assert_eq!(read.lines, lines);
    assert_eq!(read.tracked_changes, 9);
    assert_eq!(read.taken_out, [" dropped", "dropped too", "and dropped"]);
    let header = read_file("header-with-changes.odt");
    assert_eq!(header.margins, [["Draft"], ["Page 1"]]);
    assert_eq!(header.tracked_changes, 1);
}

#[test]
fn earlier_versions_are_counted_and_never_read() {
    let read = read_file("two-earlier-versions.odt");
    assert_eq!(read.lines, ["As Ben last saved it."]);
    assert_eq!(read.beside.earlier_versions, 2);
    assert!(!format!("{read:?}").contains("Version"), "{read:?}");
}

#[test]
fn a_file_is_what_is_in_it() {
    let template = office_file("Letterhead.ott");
    let file = TextFile::open(&template, ReadLimits::default()).unwrap();
    assert!(file.is_template());
    assert_eq!(read(&template).unwrap().lines, ["Dear"]);
    assert!(
        !TextFile::open(&office_file("letter.odt"), ReadLimits::default())
            .unwrap()
            .is_template()
    );
    assert_eq!(why_not("table.ods"), OpenError::OtherKind(OdfKind::Spreadsheet));
    assert_eq!(why_not("presentation.odp"), OpenError::OtherKind(OdfKind::Presentation));
    assert_eq!(why_not("flat-letter.fodt"), OpenError::Flat(OdfKind::Text));
    assert_eq!(why_not("Holiday.odt"), OpenError::NotAnOdfFile);
}

#[test]
fn a_word_file_is_no_opendocument_file_with_a_password_or_without() {
    for name in ["letter.docx", "password.docx"] {
        let bytes = std::fs::read(folders::folder("tests/office/docx").join(name)).unwrap();
        assert_eq!(read(&bytes).unwrap_err(), OpenError::NotAnOdfFile, "{name}");
    }
}

#[test]
fn a_password_is_seen_in_the_manifest_and_damage_is_damage() {
    let password = OpenError::Unreadable(Error::PasswordProtected);
    assert_eq!(why_not("password.odt"), password);
    assert_eq!(why_not("password-of-each-part.odt"), password);
    assert!(matches!(
        why_not("damaged.odt"),
        OpenError::Unreadable(Error::Damaged { .. })
    ));
}

#[test]
fn a_macro_and_a_signature_are_named_and_not_read() {
    let read = read_file("macro.odt");
    assert_eq!(read.lines, ["This file has a macro."]);
    assert_eq!(read.beside.macros, 1);
    assert!(!format!("{read:?}").contains("Basic"));
    let read = read_file("signed.odt");
    assert_eq!(read.beside.signatures, 1);
    assert!(read.unread.is_empty(), "{:?}", read.unread);
}

#[test]
fn a_picture_on_the_internet_is_a_picture_and_nobody_asks_for_it() {
    let read = read_file("picture-from-the-internet.odt");
    assert_eq!(
        (read.pictures, read.lines.as_slice()),
        (1, ["Look: ".to_owned()].as_slice())
    );
}

#[test]
fn a_file_that_unpacks_to_very_much_is_refused() {
    let too_large = OpenError::Unreadable(Error::TooLarge(Limit::Ratio));
    assert_eq!(why_not("unpacks-to-very-much.odt"), too_large);
}

#[test]
fn a_long_text_is_read_one_paragraph_at_a_time() {
    let bytes = office_file("too-much-text.odt");
    // Far less than its 9 MB of paragraphs.
    let limits = ReadLimits {
        held: 1 << 16,
        ratio: 1000,
        ..ReadLimits::default()
    };
    let file = TextFile::open(&bytes, limits).unwrap();
    let mut body = file.read_body().unwrap();
    let mut blocks = 0;
    while body.next_block().unwrap().is_some() {
        blocks += 1;
    }
    body.finish().unwrap();
    assert_eq!(blocks, 150_000);
}

#[test]
fn reading_stops_when_it_is_told_to() {
    let asked = std::sync::Arc::new(AtomicUsize::new(0));
    let counted = std::sync::Arc::clone(&asked);
    let stop = StopSignal::new(move || counted.fetch_add(1, Ordering::Relaxed) > 40);
    let limits = ReadLimits {
        stop,
        ratio: 1000,
        ..ReadLimits::default()
    };
    let bytes = office_file("too-much-text.odt");
    let stopped = TextFile::open(&bytes, limits).map_err(|error| match error {
        OpenError::Unreadable(error) => error,
        other => panic!("{other}"),
    });
    let stopped = stopped.and_then(|file| file.read_body());
    assert_eq!(stopped.map(drop), Err(Error::Stopped));
}

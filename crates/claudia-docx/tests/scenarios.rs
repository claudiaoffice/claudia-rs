//! What each scenario of `doc/specs/e18-10/word-import.feature` needs of a Word file, on the files in `tests/office/docx`.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

mod reading;

use claudia_docx::{OpenError, WordFile, WordPart};
use claudia_office_package::{Error, Limit, ReadLimits, Unread, UnreadKind};
use reading::{Read, folder};

const NOON: &str = "Meet me at noon";

/// The names of what is unread, sorted, without those that every file has.
fn names(read: &Read) -> Vec<String> {
    let shown = |unread: &Unread| match unread.kind {
        UnreadKind::Relationship => format!("to {}", unread.name.local.rsplit('/').next().unwrap_or_default()),
        UnreadKind::Part => format!("part {}", unread.name.local),
        UnreadKind::Element | UnreadKind::Attribute | UnreadKind::Value | UnreadKind::Text => unread.name.local.clone(),
    };
    let mut names: Vec<_> = read.unread.iter().map(shown).collect();
    names.sort();
    names
}

/// The bytes of the small file `name` in `tests/office/docx`.
fn office_file(name: &str) -> Vec<u8> {
    let path = folder("tests/office/docx").join(format!("{name}.docx"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn read(name: &str) -> Read {
    reading::read(&office_file(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn refused(name: &str) -> OpenError {
    reading::read(&office_file(name)).expect_err("it cannot be read")
}

#[test]
fn a_plain_letter_has_nothing_but_its_lines() {
    let letter = read("letter");
    assert_eq!(letter.lines, ["Dear Ben,", "thank you for the bread.", "", "Ana"]);
    assert_eq!(letter.looks, 0);
    // The size of its page, and nothing else.
    assert_eq!(names(&letter), Vec::<String>::new());
}

#[test]
fn a_plain_letter_of_libreoffice_has_no_look() {
    let letter = read("letter-of-libreoffice");
    assert_eq!(letter.lines, ["Dear Ben,", "thank you.", "Ana"]);
    assert_eq!(letter.looks, 0);
    assert_eq!(names(&letter), Vec::<String>::new());
}

#[test]
fn a_report_has_three_paragraphs_and_two_footnotes() {
    for name in ["report", "report-strict"] {
        let report = read(name);
        assert_eq!(report.lines, ["One.", "Two.", "Three."], "{name}");
        let notes = [
            (1, vec!["The first note.".to_owned()]),
            (2, vec!["The second note.".to_owned()]),
        ];
        assert_eq!(report.notes, notes, "{name}: not the lines above them");
        assert_eq!(report.referred_to, [1, 2], "{name}");
        assert_eq!(names(&report), Vec::<String>::new(), "{name}");
    }
}

#[test]
fn forty_footnotes_are_forty() {
    let read = read("forty-footnotes");
    assert_eq!(
        (read.lines.len(), read.notes.len(), read.referred_to.len()),
        (40, 40, 40)
    );
}

#[test]
fn an_endnote_is_a_note_too() {
    let read = read("endnotes");
    assert_eq!(read.notes, [(1, vec!["At the end.".to_owned()])]);
    assert_eq!(read.referred_to, [1]);
}

#[test]
fn comments_headers_and_a_table_are_known_for_what_they_are() {
    let read = read("comments-header-table");
    assert_eq!((read.comments.len(), read.margins.len(), read.tables), (3, 1, 1));
    assert_eq!(read.lines, ["One", "a", "b", ""]);
}

/// Must not break: E18.10. The key risk of comments, headers and footers: their words get into the text, or nobody learns
/// that they stay out.
#[test]
fn must_not_break_comments_headers_and_footers_stay_apart_from_the_text() {
    let read = read("comment-header-footer");
    assert_eq!(read.lines, ["The text"]);
    assert_eq!(read.comments, [["Really?"]]);
    assert_eq!(read.margins, [["Draft"], ["Page 1"]]);
}

#[test]
fn headings_bold_words_and_lists_are_a_look() {
    let read = read("look");
    assert_eq!(read.lines, ["Shopping", "Buy today:", "Bread", "Milk"]);
    assert_eq!(read.looks, 4, "a heading, a bold word and two lines of a list");
    assert_eq!(names(&read), ["to numbering"], "of which the lines have their dots");
}

#[test]
fn something_unknown_is_named_and_its_words_are_found() {
    let read = read("something-unknown");
    assert_eq!(read.lines, ["Before.", "Words in a gadget", "A formula: a+b", "xyz"]);
    assert_eq!(names(&read), ["gadget", "gadget", "oMath"]);
}

/// Must not break: E18.10. The key risk of an import: words inside something claudia does not have are lost, or come in
/// twice.
#[test]
fn must_not_break_words_inside_something_are_found_exactly_once() {
    for name in [
        "words-in-table",
        "words-in-form-field",
        "words-in-text-box",
        "words-in-footnote",
    ] {
        let read = read(name);
        let lines = read.lines.iter().chain(read.notes.iter().flat_map(|(_, lines)| lines));
        let times: usize = lines.map(|line| line.matches(NOON).count()).sum();
        assert_eq!(times, 1, "{name}");
    }
    assert_eq!(read("words-in-table").tables, 1);
    assert_eq!(read("words-in-text-box").text_boxes, 1);
    assert_eq!(read("words-in-form-field").lines, ["When? Meet me at noon"]);
}

#[test]
fn a_table_is_read_row_by_row() {
    assert_eq!(read("table-of-bread").lines, ["Bread", "2", "Milk", "1", ""]);
    let nested = read("nested-table");
    assert_eq!(nested.lines, ["Outer", "Inner", "After inner", ""]);
    assert_eq!(nested.tables, 2);
}

/// Must not break: E18.10. The key risk of tracked changes: words that Ben deleted show up again.
#[test]
fn must_not_break_tracked_changes_are_read_as_if_accepted() {
    let read = read("tracked-changes");
    assert_eq!(
        read.lines,
        [
            "Say new words.",
            "First half, second half.",
            "stays",
            "moved",
            "now bold",
            "new row",
            "End."
        ]
    );
    assert_eq!(
        read.tracked_changes, 6,
        "two words, two moves, a row, and words in a row"
    );
}

#[test]
fn of_a_field_only_its_result_is_words() {
    let read = read("fields");
    assert_eq!(
        read.lines,
        [
            "Page 7 of 9",
            "It is so.",
            "First chapter",
            "Second chapter",
            "Colour: green",
            "An entry for the index."
        ]
    );
    assert_eq!(read.used_by_fields, ["hidden in the code"]);
}

#[test]
fn content_controls_are_seen_through_at_every_level() {
    assert_eq!(
        read("content-controls").lines,
        [
            "Around a paragraph",
            "Twice inside",
            "Around a run.",
            "In a cell",
            "Around a cell",
            "Around a row",
            "Click here to enter text."
        ]
    );
}

#[test]
fn special_characters_are_words_too() {
    let read = read("special-characters");
    assert_eq!(
        read.lines,
        [
            "no\u{2011}break, soft\u{AD}hyphen,\ttab,\nline,\nreturn,\n\u{F04A}€",
            "[not kept kept ]",
            "To a link."
        ]
    );
    assert_eq!(read.links, ["rIdLink"]);
    assert_eq!(names(&read), ["to hyperlink"], "nobody asked where it leads");
}

#[test]
fn where_a_link_leads_is_known_but_not_asked() {
    let bytes = office_file("special-characters");
    let file = WordFile::open(&bytes, ReadLimits::default()).unwrap();
    let main = "word/document.xml";
    let link = file.follow_id(main, "rIdLink").unwrap();
    let outside = claudia_ooxml::RelationshipTarget::External("https://example.invalid/bread".to_owned());
    assert_eq!(link.target, outside);
    let unread = file.unread();
    assert!(
        !unread.iter().any(|unread| unread.raw.contains("example")),
        "{unread:?}"
    );
}

/// Must not break: E18.10. The key risk of a file with macros or with a picture on the internet: something runs or is
/// fetched. Nothing in these libraries can do either; what is left is to say so.
#[test]
fn must_not_break_macros_and_pictures_elsewhere_are_named() {
    let read_macro = read("macro");
    assert_eq!(
        (read_macro.macros, read_macro.lines),
        (1, vec!["This file has a macro.".to_owned()])
    );

    let picture = read("picture-from-the-internet");
    assert_eq!(picture.lines, ["Look: "]);
    let named = names(&picture);
    assert!(
        named.contains(&"pic".to_owned()) && named.contains(&"to image".to_owned()),
        "{named:?}"
    );
    let address = "https://example.invalid/picture.png";
    assert!(picture.unread.iter().any(|unread| unread.raw == address));
}

#[test]
fn a_drawing_and_its_picture_are_answered_for_as_one() {
    let picture = read("picture-from-the-internet");
    let drawn = picture.unread.iter().find(|unread| unread.name.local == "pic").unwrap();
    let bytes = office_file("picture-from-the-internet");
    let file = WordFile::open(&bytes, ReadLimits::default()).unwrap();
    assert_eq!(file.follow_all_in(drawn).unwrap().len(), 1);
    assert!(!file.unread().iter().any(|unread| unread.raw.contains("example")));
}

#[test]
fn every_part_has_the_name_by_which_its_links_are_found() {
    let bytes = office_file("comment-header-footer");
    let file = WordFile::open(&bytes, ReadLimits::default()).unwrap();
    let names: Vec<_> = file
        .parts()
        .iter()
        .map(|part| match part {
            WordPart::Body(part) => part.name(),
            WordPart::Footnotes(part) | WordPart::Endnotes(part) => part.name(),
            WordPart::Comments(part) => part.name(),
            WordPart::Header(part) | WordPart::Footer(part) => part.name(),
            WordPart::Macros => "macros",
        })
        .collect();
    assert_eq!(
        names,
        [
            "word/document.xml",
            "word/comments.xml",
            "word/header1.xml",
            "word/footer1.xml"
        ]
    );
}

#[test]
fn a_file_that_cannot_be_read_says_why() {
    assert_eq!(refused("Holiday"), OpenError::NotAWordFile);
    assert_eq!(refused("password"), OpenError::Unreadable(Error::PasswordProtected));
    assert!(matches!(
        refused("damaged"),
        OpenError::Unreadable(Error::Damaged { .. })
    ));
    assert_eq!(
        refused("unpacks-to-very-much"),
        OpenError::Unreadable(Error::TooLarge(Limit::Ratio))
    );
    let workbook = std::fs::read(folder("tests/golden/xlsx/charts/source.xlsx")).unwrap();
    assert_eq!(reading::read(&workbook).unwrap_err(), OpenError::NotAWordFile);
    let text = std::fs::read(folder("tests/golden/odt/lists/source.odt")).unwrap();
    assert_eq!(reading::read(&text).unwrap_err(), OpenError::NotAWordFile);
}

#[test]
fn a_very_long_text_is_read_one_paragraph_at_a_time() {
    let read = read("too-much-text");
    assert_eq!(read.lines.len(), 150_000);
    let characters: usize = read.lines.iter().map(String::len).sum();
    assert!(characters > 4 << 20, "{characters}, more than one import takes");
}

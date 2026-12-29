//! The scenarios of `doc/specs/e18-10/opendocument.feature`, and those of `word-import.feature` with `.odt` files, that need no
//! window. What claudia says before she imports is checked on the report.

use claudia_composes_office::{OdtFormat, WordFormat, read_text};
use claudia_office::LossEffect::{Changed, Gone};
use claudia_office::{LossKind, OfficeFileKind, ReadError};
use claudia_office_package::{ReadLimits, StopSignal};

use crate::{creating_step, import, imported, lines, office_file, spots, told};

const NOON: &str = "Meet me at noon";

/// Must not break: E18.10. The key risk of an import: a note's words are lost, or nobody is told that they moved.
#[test]
fn must_not_break_a_letter_with_two_footnotes() {
    let report = imported("report");
    assert_eq!(told(&report.report), [(Changed, LossKind::Footnote, 2)]);
    assert_eq!(spots(&report.report, LossKind::Footnote), [1, 2]);
    assert_eq!(
        lines(&report),
        ["One.", "Two.", "Three.", "The first note.", "The second note."]
    );
}

/// Must not break: E18.10. The key risk of a report: a plain letter has losses, and nobody reads the reports any more.
#[test]
fn must_not_break_a_plain_letter_from_libreoffice_loses_nothing() {
    for name in ["letter", "letter-of-libreoffice"] {
        assert_eq!(told(&imported(name).report), [], "{name}: everything comes along");
    }
    assert_eq!(
        lines(&imported("letter")),
        ["Dear Ben,", "thank you for the bread.", "", "Ana"]
    );
}

/// Must not break: E18.10. The key risk of tracked changes: words that Ben deleted get into the document, where everyone
/// can read them.
#[test]
fn must_not_break_deleted_words_are_nowhere_in_what_is_made() {
    let imported = imported("tracked-changes");
    assert_eq!(
        lines(&imported),
        [
            "Say new words.",
            "First half, second half.",
            "stays",
            "moved",
            "now bold",
            "new row",
            "Kept, all of it.",
            "End."
        ]
    );
    let step = creating_step(&imported);
    assert!(step.contains("now bold"), "the step shows its text");
    for deleted in ["old row", "dropped", "Ben"] {
        assert!(!step.contains(deleted), "{deleted}");
    }
    assert!(!step.replace("bold", "").contains("old"));
    let told = told(&imported.report);
    assert!(told.contains(&(Changed, LossKind::TrackedChange, 8)), "{told:?}");
}

/// Must not break: E18.10. The key risk of earlier versions: their words come in, or nobody is told that they do not.
#[test]
fn must_not_break_earlier_versions_are_nowhere_in_what_is_made() {
    let imported = imported("two-earlier-versions");
    assert_eq!(told(&imported.report), [(Gone, LossKind::EarlierVersion, 2)]);
    assert_eq!(lines(&imported), ["As Ben last saved it."]);
    let step = creating_step(&imported);
    assert!(step.contains("last saved") && !step.contains("draft"));
}

#[test]
fn a_template_is_an_ordinary_text() {
    let letterhead = import(&office_file("Letterhead.ott")).unwrap();
    assert_eq!(lines(&letterhead), ["Dear"]);
    assert_eq!(told(&letterhead.report), []);
}

#[test]
fn a_file_that_cant_be_imported() {
    let files = [
        ("password.odt", ReadError::PasswordProtected),
        ("password-of-each-part.odt", ReadError::PasswordProtected),
        ("damaged.odt", ReadError::Damaged),
        ("too-much-text.odt", ReadError::TooLarge),
        ("Holiday.odt", ReadError::NotThisFormat),
        ("table.ods", ReadError::OtherKind(OfficeFileKind::Spreadsheet)),
        ("presentation.odp", ReadError::OtherKind(OfficeFileKind::Presentation)),
        ("flat-letter.fodt", ReadError::SingleXmlFile(OfficeFileKind::Text)),
    ];
    for (name, what_is_wrong) in files {
        assert_eq!(import(&office_file(name)), Err(what_is_wrong), "{name}");
    }
}

/// Each format says of the other's files that they are none of its own, so that either can be asked first. Of half a file,
/// and of one beyond the limits for any file, both say the same.
#[test]
fn a_file_is_what_is_in_it_whatever_it_is_called() {
    let as_word: fn(&[u8]) -> _ = |file| read_text::<WordFormat>(file, ReadLimits::default());
    for (folder, read_by_the_other) in [("odt", as_word), ("docx", import)] {
        let files = std::fs::read_dir(crate::folder("tests/office").join(folder)).unwrap();
        for file in files.map(|file| file.unwrap().path()) {
            let answer = match file.file_stem().unwrap().to_str().unwrap() {
                "damaged" => ReadError::Damaged,
                "unpacks-to-very-much" => ReadError::TooLarge,
                _ => ReadError::NotThisFormat,
            };
            assert_eq!(
                read_by_the_other(&std::fs::read(&file).unwrap()),
                Err(answer),
                "{file:?}"
            );
        }
    }
}

#[test]
fn a_small_file_that_unpacks_to_something_enormous() {
    let limits = ReadLimits {
        unpacked_size: 8 << 20,
        ..ReadLimits::default()
    };
    let file = office_file("unpacks-to-very-much.odt");
    assert_eq!(read_text::<OdtFormat>(&file, limits), Err(ReadError::TooLarge));
    assert_eq!(import(&file), Err(ReadError::TooLarge));
}

#[test]
fn reading_stops_when_ana_cancels() {
    let limits = ReadLimits {
        stop: StopSignal::new(|| true),
        ..ReadLimits::default()
    };
    let read = read_text::<OdtFormat>(&office_file("report.odt"), limits);
    assert_eq!(read, Err(ReadError::Stopped));
}

#[test]
fn a_file_with_macros() {
    let imported = imported("macro");
    assert_eq!(told(&imported.report), [(Gone, LossKind::Macro, 1)]);
    assert_eq!(lines(&imported), ["This file has a macro."]);
}

#[test]
fn a_signed_file() {
    assert_eq!(
        told(&imported("signed").report),
        [(Gone, LossKind::DigitalSignature, 1)]
    );
}

/// Nothing in this crate or below it can ask an address; that is what the layers are for. Here: the address is not in the
/// text, and the picture is told of once.
#[test]
fn a_file_that_points_to_the_internet() {
    let imported = imported("picture-from-the-internet");
    assert_eq!(told(&imported.report), [(Gone, LossKind::Picture, 1)]);
    assert_eq!(lines(&imported), ["Look: "]);
}

/// Must not break: E18.10. The key risk of two formats: the same thing has other words in each, or is told of in one only.
/// The files of both folders have the same in them, written by one hand.
#[test]
fn must_not_break_the_same_text_as_a_word_file_says_the_same() {
    for name in [
        "letter",
        "report",
        "endnotes",
        "comments-header-table",
        "comment-header-footer",
        "look",
        "table-of-bread",
        "nested-table",
        "macro",
        "picture-from-the-internet",
    ] {
        let word = std::fs::read(crate::folder("tests/office/docx").join(format!("{name}.docx"))).unwrap();
        let word = read_text::<WordFormat>(&word, ReadLimits::default()).unwrap();
        let odt = imported(name);
        assert_eq!(lines(&odt), lines(&word), "{name}");
        assert_eq!(told(&odt.report), told(&word.report), "{name}");
    }
}

#[test]
fn comments_headers_and_footers_stay_out() {
    let imported = imported("comment-header-footer");
    assert_eq!(lines(&imported), ["The text"]);
    assert_eq!(
        told(&imported.report),
        [(Gone, LossKind::Comment, 1), (Gone, LossKind::HeaderOrFooter, 2)]
    );
}

#[test]
fn something_claudia_has_no_name_for() {
    let imported = imported("something-unknown");
    assert_eq!(told(&imported.report), [(Changed, LossKind::SomethingUnknown, 3)]);
    assert_eq!(lines(&imported), ["Before.", "Words in a gadget", "xyz", "Loose words"]);
}

/// Must not break: E18.10. The key risk of what claudia does not have yet: its words are lost, or come in twice, or nobody
/// is told.
#[test]
fn must_not_break_words_inside_something_claudia_doesnt_have_yet() {
    let boxes = imported("words-in-text-box");
    assert_eq!(lines(&boxes), ["Before the box.After the box.", NOON, "In a shape"]);
    assert_eq!(told(&boxes.report), [(Changed, LossKind::TextBox, 2)]);

    let forms = imported("form-fields");
    assert_eq!(
        lines(&forms),
        [
            "When? Meet me at noon",
            "Old: as before",
            "Done ☒",
            "Name: Ben",
            "M",
            "<Your town>",
            "Typed in☒ I agree"
        ]
    );
    assert_eq!(told(&forms.report), [(Changed, LossKind::FormField, 8)]);

    let controls = imported("content-controls");
    assert_eq!(
        lines(&controls),
        ["Around a run.", "Click here to enter text.", "☒ done"]
    );
    assert_eq!(told(&controls.report), [(Changed, LossKind::FormField, 2)]);
}

#[test]
fn lists_sections_pages_and_links() {
    let nested = imported("sections-and-lists");
    let expected = [
        "Before.",
        "In two sections",
        "Above the list",
        "Outer",
        "Deeper",
        "Numbered",
        "After.",
    ];
    assert_eq!(lines(&nested), expected);
    assert_eq!(told(&nested.report), [(Changed, LossKind::TextLook, 1)]);

    let pages = imported("pages");
    assert_eq!(told(&pages.report), [(Changed, LossKind::PageLayout, 1)]);
    assert_eq!(spots(&pages.report, LossKind::PageLayout), [2, 3]);

    let link = imported("link");
    assert_eq!(lines(&link), ["To a link."]);
    assert_eq!(told(&link.report), [(Changed, LossKind::Link, 1)]);

    let ruby = imported("ruby");
    assert_eq!(lines(&ruby), ["Read 漢字(kanji) aloud."]);
    assert_eq!(told(&ruby.report), [(Changed, LossKind::TextLook, 1)]);
}

#[test]
fn fields_come_in_as_they_read_now() {
    let fields = imported("fields");
    assert_eq!(
        lines(&fields),
        [
            "Page 7 of 9",
            "Today is 1 December, Ben.",
            "It is so.",
            "Contents",
            "First chapter\t1",
            "Second chapter\t2",
            "Colour: green",
            "An entry for the index.",
            "Figure 1, Bakery",
            "Cited (Knuth)."
        ]
    );
    assert_eq!(
        told(&fields.report),
        [(Changed, LossKind::FormField, 1), (Changed, LossKind::UpdatingField, 9)]
    );
}

#[test]
fn drawings_and_objects_are_told_of_for_what_they_show() {
    let drawings = imported("drawings");
    assert_eq!(
        lines(&drawings),
        [
            "A picture: ",
            "A group: ",
            "In a group",
            "Letters: ",
            "Big and curved",
            "A link: ",
            "Nothing in it: "
        ]
    );
    assert_eq!(
        told(&drawings.report),
        [
            (Gone, LossKind::Picture, 2),
            (Gone, LossKind::Drawing, 2),
            (Changed, LossKind::TextBox, 2)
        ]
    );
    let objects = imported("objects");
    assert_eq!(
        lines(&objects),
        [
            "A formula: (a+b)/2",
            "A chart: ",
            "A table of another program: ",
            "Something old: "
        ]
    );
    assert_eq!(
        told(&objects.report),
        [
            (Gone, LossKind::Chart, 1),
            (Gone, LossKind::EmbeddedFile, 2),
            (Changed, LossKind::Formula, 1)
        ]
    );
}

#[test]
fn hidden_words_come_in_and_are_told_of() {
    let hidden = imported("hidden");
    assert_eq!(
        lines(&hidden),
        [
            "Seen not seen but this",
            "All hidden",
            "Hidden by its named style",
            "In a hidden section",
            "Hidden for now",
            "Shown for now",
            "told nobodyField",
            "Hidden by a field"
        ]
    );
    let told = told(&hidden.report);
    assert!(told.contains(&(Changed, LossKind::HiddenText, 4)), "{told:?}");
    let details = hidden.report.losses().flat_map(claudia_office::Loss::details);
    assert_eq!(details.count(), 0, "the report does not say what was hidden");
}

#[test]
fn words_that_are_easily_damaged_on_the_way() {
    assert_eq!(
        lines(&imported("special-characters")),
        [
            "no\u{2011}break, soft\u{ad}hyphen,\ttab,\nline, 🍞",
            "not kept  kept ",
            "   three, a line",
            "one blank □■●\u{fffd} here",
            "Next page mark",
            "☺",
            "laid out"
        ]
    );
}

/// The words of a header, taken out, hidden or not, stay out with it.
#[test]
fn a_header_with_changes_and_one_that_is_switched_off() {
    let imported = imported("header-with-changes");
    assert_eq!(lines(&imported), ["The text"]);
    assert_eq!(told(&imported.report), [(Gone, LossKind::HeaderOrFooter, 2)]);
}

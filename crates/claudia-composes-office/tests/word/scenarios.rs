//! The scenarios of `doc/specs/e18-10/word-import.feature` that need no window, each named after its scenario. What claudia
//! says before she imports is checked on the report.

use claudia_office::LossEffect::{Changed, Gone};
use claudia_office::LossKind;
use claudia_office::ReadError;
use claudia_office_package::{ReadLimits, StopSignal};

use crate::made_file::{MadeFile, paragraph, run};
use crate::{import, imported, lines, office_file, spots, told};

const NOON: &str = "Meet me at noon";

/// Must not break: E18.10. The key risk of an import: a note's words are lost, or nobody is told that they moved.
#[test]
fn must_not_break_a_report_with_two_footnotes() {
    for name in ["report", "report-strict"] {
        let report = imported(name);
        assert_eq!(told(&report.report), [(Changed, LossKind::Footnote, 2)], "{name}");
        assert_eq!(
            spots(&report.report, LossKind::Footnote),
            [1, 2],
            "where the text refers to them"
        );
        assert_eq!(
            lines(&report),
            ["One.", "Two.", "Three.", "The first note.", "The second note."],
            "{name}"
        );
        assert!(report.text.creating_step().is_ok(), "a document can be made of it");
    }
}

#[test]
fn nothing_is_lost() {
    for name in ["letter", "letter-of-libreoffice"] {
        let letter = imported(name);
        assert_eq!(told(&letter.report), [], "{name}: everything comes along");
        assert_eq!(lines(&letter)[0], "Dear Ben,", "{name}");
    }
    assert_eq!(
        lines(&imported("letter")),
        ["Dear Ben,", "thank you for the bread.", "", "Ana"]
    );
}

#[test]
fn what_is_gone_comes_before_what_is_changed() {
    let imported = imported("comments-header-table");
    assert_eq!(
        told(&imported.report),
        [
            (Gone, LossKind::Comment, 3),
            (Gone, LossKind::HeaderOrFooter, 1),
            (Changed, LossKind::Table, 1)
        ]
    );
    assert_eq!(spots(&imported.report, LossKind::Table), [2]);
}

#[test]
fn many_of_one_kind_are_one_line() {
    let imported = imported("forty-footnotes");
    assert_eq!(told(&imported.report), [(Changed, LossKind::Footnote, 40)]);
    assert_eq!(imported.text.paragraphs().len(), 80);
}

#[test]
fn bold_words_headings_and_lists_until_claudia_has_them() {
    let imported = imported("look");
    assert_eq!(told(&imported.report), [(Changed, LossKind::TextLook, 1)], "one line");
    assert_eq!(spots(&imported.report, LossKind::TextLook), [1, 2, 3]);
    assert_eq!(lines(&imported), ["Shopping", "Buy today:", "Bread", "Milk"]);
}

#[test]
fn something_claudia_has_no_name_for() {
    let imported = imported("something-unknown");
    assert_eq!(
        told(&imported.report),
        [
            (Changed, LossKind::Formula, 1),
            (Changed, LossKind::SomethingUnknown, 2)
        ]
    );
    assert_eq!(spots(&imported.report, LossKind::SomethingUnknown), [2, 4]);
    assert_eq!(
        lines(&imported),
        ["Before.", "Words in a gadget", "A formula: a+b", "xyz"]
    );
}

/// Must not break: E18.10. The key risk of what claudia does not have yet: its words are lost, or come in twice, or nobody
/// is told.
#[test]
fn must_not_break_words_inside_something_claudia_doesnt_have_yet() {
    let things = [
        ("words-in-table", LossKind::Table, vec!["Before.", NOON, "After."]),
        (
            "words-in-form-field",
            LossKind::FormField,
            vec!["When? Meet me at noon"],
        ),
        (
            "words-in-text-box",
            LossKind::TextBox,
            vec!["Before the box.After the box.", NOON],
        ),
        ("words-in-footnote", LossKind::Footnote, vec!["See", NOON]),
    ];
    for (name, thing, expected) in things {
        let imported = imported(name);
        assert_eq!(lines(&imported), expected, "{name}");
        assert_eq!(told(&imported.report), [(Changed, thing, 1)], "{name}");
    }
}

#[test]
fn the_words_of_a_table_come_row_by_row() {
    let words: Vec<_> = lines(&imported("table-of-bread"))
        .join("|")
        .split('|')
        .map(str::to_owned)
        .collect();
    assert_eq!(words, ["Bread", "2", "Milk", "1", ""]);
    let nested = imported("nested-table");
    assert_eq!(lines(&nested), ["Outer", "Inner", "After inner", ""]);
    assert_eq!(told(&nested.report), [(Changed, LossKind::Table, 2)]);
}

/// Must not break: E18.10. The key risk of tracked changes: words that Ben deleted get into the document, where everyone
/// can read them.
#[test]
fn must_not_break_changes_ben_tracked_come_in_as_if_accepted() {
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
            "End."
        ]
    );
    let step = format!("{:?}", imported.text.creating_step().unwrap());
    assert!(step.contains("now bold"), "the step shows its text");
    assert!(
        !step.contains("old row") && !step.replace("bold", "").contains("old"),
        "nowhere in the history either"
    );
    let told = told(&imported.report);
    assert!(
        told.iter()
            .any(|(effect, kind, count)| (*effect, *kind) == (Changed, LossKind::TrackedChange) && *count > 1),
        "{told:?}"
    );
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
fn a_file_that_cant_be_imported() {
    let files = [
        ("password", ReadError::PasswordProtected),
        ("damaged", ReadError::Damaged),
        ("too-much-text", ReadError::TooLarge),
        ("Holiday", ReadError::NotThisFormat),
    ];
    for (name, what_is_wrong) in files {
        assert_eq!(import(&office_file(name)), Err(what_is_wrong), "{name}");
    }
}

#[test]
fn a_small_file_that_unpacks_to_something_enormous() {
    let limits = ReadLimits {
        unpacked_size: 8 << 20,
        ..ReadLimits::default()
    };
    let file = office_file("unpacks-to-very-much");
    let read = claudia_composes_office::read_text::<claudia_composes_office::WordFormat>(&file, limits);
    assert_eq!(read, Err(ReadError::TooLarge));
    assert_eq!(import(&file), Err(ReadError::TooLarge));
}

/// The notes are held until the text refers to them, all of them at a time.
#[test]
fn many_notes_are_together_held_to_the_limit() {
    let body = paragraph(
        &(1..=9)
            .map(|id| format!(r#"<w:r><w:footnoteReference w:id="{id}"/></w:r>"#))
            .collect::<Vec<_>>()
            .concat(),
    );
    let note = |id| {
        format!(
            r#"<w:footnote w:id="{id}">{}</w:footnote>"#,
            paragraph(&run("a").repeat(20))
        )
    };
    let file = MadeFile::of_body(&body).with(
        "footnotes",
        "footnotes",
        &(1..=9).map(note).collect::<Vec<_>>().concat(),
    );
    let read = |held| {
        let limits = ReadLimits {
            held,
            ..ReadLimits::default()
        };
        claudia_composes_office::read_text::<claudia_composes_office::WordFormat>(&file.bytes(), limits)
    };
    // A note has fewer than 100 elements and attributes: each fits by itself, and nine do not.
    assert_eq!(read(200 * ReadLimits::HELD_NAME), Err(ReadError::TooLarge));
    assert!(read(1000 * ReadLimits::HELD_NAME).is_ok());
}

#[test]
fn a_file_with_macros() {
    let imported = imported("macro");
    assert_eq!(told(&imported.report), [(Gone, LossKind::Macro, 1)]);
    assert_eq!(lines(&imported), ["This file has a macro."]);
}

/// Nothing in this crate or below it can ask an address; that is what the layers are for. Here: the address is not in the
/// text, and the picture is told of once.
#[test]
fn a_file_that_points_to_the_internet() {
    let imported = imported("picture-from-the-internet");
    assert_eq!(told(&imported.report), [(Gone, LossKind::Picture, 1)]);
    assert_eq!(lines(&imported), ["Look: "]);
}

#[test]
fn reading_stops_when_ana_cancels() {
    let limits = ReadLimits {
        stop: StopSignal::new(|| true),
        ..ReadLimits::default()
    };
    let file = office_file("report");
    let read = claudia_composes_office::read_text::<claudia_composes_office::WordFormat>(&file, limits);
    assert_eq!(read, Err(ReadError::Stopped));
}

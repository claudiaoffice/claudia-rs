//! What an import leaves in its document, written by this version and read by any (D3247).
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the tests, where a record not made is the failure wanted"
)]

use std::num::NonZeroU32;

use claudia_composes::{EXCHANGE_TEXT_LIMIT, ExchangeText};
use claudia_core::replication::{AllowAll, AuthorId, Dot, Key, OpeningId, Primitive, Primitives, Replica, Value};
use claudia_core::storage::SealedStep;
use claudia_exchange::{ExchangeParagraph, PageSetup};
use claudia_office::{
    FileFormat, ImportRecord, Loss, LossEffect, LossKind, LossReport, LossSpot, NewerLoss, RecordedImport,
    RecordedLosses,
};

fn number(number: u32) -> NonZeroU32 {
    NonZeroU32::new(number).unwrap()
}

fn set(register: &str, value: Value) -> Primitive {
    Primitive::Set {
        register: Key::of_document(register),
        value: Some(value),
        replaces: Vec::new(),
    }
}

fn two_footnotes() -> LossReport {
    [Loss::new(LossKind::Footnote, LossEffect::Changed)
        .times(number(2))
        .at(LossSpot::Paragraph(number(4)))
        .detailed("see \"p. 3\"")]
    .into_iter()
    .collect()
}

/// What is read of an import whose losses were written as `losses`.
fn losses_in(losses: &[u8]) -> Option<RecordedLosses> {
    let step = Primitives(vec![
        set("import-format", Value::Text("docx".to_owned())),
        set("import-losses", Value::Bytes(losses.to_vec())),
    ]);
    RecordedImport::of(&step).expect("an import").losses
}

fn losses_of(lines: &str) -> RecordedLosses {
    losses_in(format!(r#"{{"losses":[{lines}]}}"#).as_bytes()).expect("losses that can be read")
}

/// Must not break: E18.10. The key risk of the import's entry in the history: a later version cannot read what this one
/// wrote. These are the registers in documents people keep; they may gain fields, never change.
#[test]
fn must_not_break_the_registers_in_a_document_are_these() {
    let record = ImportRecord::new("Report.docx", FileFormat::Docx, two_footnotes());
    let losses = br#"{"losses":[{"kind":"footnote","effect":"changed","count":2,"spots":[{"paragraph":4}],"details":["see \"p. 3\""]}]}"#;
    assert_eq!(
        record.registers(),
        vec![
            set("import-format", Value::Text("docx".to_owned())),
            set("import-file", Value::Text("Report.docx".to_owned())),
            set("import-losses", Value::Bytes(losses.to_vec())),
        ]
    );
}

/// Ben's device gets Ana's import as a sealed step, and reads all of it.
#[test]
fn everyone_on_the_document_reads_what_the_import_left() {
    let text = ExchangeText::new(vec![ExchangeParagraph::new("Hello")]);
    let mut step = text.creating_step().unwrap();
    step.0
        .extend(ImportRecord::new("Report.docx", FileFormat::Docx, two_footnotes()).registers());
    let mut ana = Replica::new(OpeningId::from_random(7));
    let sealed = SealedStep::seal(ana.create(AuthorId(1), 0, step, &AllowAll).unwrap());
    let received = sealed.unseal().unwrap();
    assert_eq!(
        RecordedImport::of(&received.payload),
        Some(RecordedImport {
            file_name: "Report.docx".to_owned(),
            file_format: Some(FileFormat::Docx),
            losses: Some(RecordedLosses {
                report: two_footnotes(),
                newer: Vec::new(),
                incomplete: false,
            }),
        })
    );
}

#[test]
fn an_import_without_losses_says_so() {
    let record = ImportRecord::new("Letter.odt", FileFormat::Odt, LossReport::default());
    let read = RecordedImport::of(&Primitives(record.registers())).unwrap();
    assert_eq!(read.losses, Some(RecordedLosses::default()));
}

#[test]
fn a_new_document_is_no_import() {
    let named = set("name", Value::Text("Thesis".to_owned()));
    let of_a_thing = Primitive::Set {
        register: Key::of(
            Dot {
                opening: OpeningId::from_random(7),
                counter: 1,
            },
            "import-format",
        ),
        value: Some(Value::Text("docx".to_owned())),
        replaces: Vec::new(),
    };
    let no_text = set("import-format", Value::Integer(1));
    assert_eq!(RecordedImport::of(&Primitives(vec![named, of_a_thing])), None);
    assert_eq!(RecordedImport::of(&Primitives(vec![no_text])), None);
}

/// Must not break: E18.10. The key risk of two versions on one document: the older one hides what it does not know, and
/// says that everything came along.
#[test]
fn must_not_break_an_older_version_tells_that_a_newer_one_lost_more() {
    let read = losses_of(
        r#"{"kind":"pivot-table","effect":"gone","count":2,"since":3},
           {"kind":"table","effect":"flattened","count":1},
           {"kind":"footnote","effect":"changed","count":5,"spots":[{"cell":"B7"},{"paragraph":4}],"details":[{"font":"Garamond"},"p. 3"],"note":true}"#,
    );
    assert_eq!(
        read.newer,
        vec![
            NewerLoss {
                kind: None,
                effect: Some(LossEffect::Gone),
                count: number(2),
            },
            NewerLoss {
                kind: Some(LossKind::Table),
                effect: None,
                count: number(1),
            },
        ]
    );
    let footnotes = Loss::new(LossKind::Footnote, LossEffect::Changed)
        .times(number(5))
        .at(LossSpot::Paragraph(number(4)))
        .detailed("p. 3");
    assert_eq!(read.report, [footnotes].into_iter().collect());
    assert!(!read.incomplete);
}

#[test]
fn a_file_format_of_a_newer_version_is_an_import_all_the_same() {
    let step = Primitives(vec![set("import-format", Value::Text("xlsx".to_owned()))]);
    let read = RecordedImport::of(&step).unwrap();
    assert_eq!(
        read,
        RecordedImport {
            file_name: String::new(),
            file_format: None,
            losses: None,
        }
    );
}

#[test]
fn a_line_that_cannot_be_read_spoils_no_other_and_is_told() {
    let read = losses_of(r#"{"kind":"macro","effect":"gone","count":0},7,{"kind":"macro","effect":"gone","count":1}"#);
    assert!(read.incomplete);
    let macros = Loss::new(LossKind::Macro, LossEffect::Gone);
    assert_eq!(read.report, [macros].into_iter().collect());
}

#[test]
fn lines_that_repeat_are_one() {
    let read = losses_of(r#"{"kind":"macro","effect":"gone","count":1},{"kind":"macro","effect":"gone","count":2}"#);
    let macros = Loss::new(LossKind::Macro, LossEffect::Gone).times(number(3));
    assert_eq!(read.report, [macros].into_iter().collect());
}

#[test]
fn losses_that_cannot_be_read_are_not_none() {
    assert_eq!(losses_in(b""), None);
    assert_eq!(losses_in(b"[]"), None);
    assert_eq!(losses_in("[".repeat(60_000).as_bytes()), None);
    let nothing = r#"{"losses":[]}"#;
    let of_length = |length: usize| format!("{nothing}{}", " ".repeat(length - nothing.len()));
    assert_eq!(
        losses_in(of_length(64 * 1024).as_bytes()),
        Some(RecordedLosses::default())
    );
    assert_eq!(losses_in(of_length(64 * 1024 + 1).as_bytes()), None);
}

/// Of a dishonest device's step, which sets a register twice, every device reads the same.
#[test]
fn the_first_of_two_sets_counts() {
    let step = Primitives(vec![
        set("import-format", Value::Text("odt".to_owned())),
        set("import-format", Value::Text("docx".to_owned())),
    ]);
    assert_eq!(RecordedImport::of(&step).unwrap().file_format, Some(FileFormat::Odt));
}

/// The name as it is written, which the record tells too, and the same name as it is read when another device wrote it.
fn kept_name(name: &str) -> [String; 2] {
    let record = ImportRecord::new(name, FileFormat::Docx, LossReport::default());
    let written = Primitives(record.registers());
    let foreign = Primitives(vec![
        set("import-format", Value::Text("docx".to_owned())),
        set("import-file", Value::Text(name.to_owned())),
    ]);
    let kept = [written, foreign].map(|step| RecordedImport::of(&step).unwrap().file_name);
    assert_eq!(record.file_name(), kept[0]);
    kept
}

#[test]
fn a_file_name_tells_no_folder_and_shows_what_it_is() {
    for (name, kept) in [
        ("/home/ana/Private/Report.docx", "Report.docx"),
        ("C:\\Users\\Ana\\Report.docx", "Report.docx"),
        ("Report\u{202e}xcod.exe\n", "Reportxcod.exe"),
        ("Bericht für Ana.docx", "Bericht für Ana.docx"),
    ] {
        assert_eq!(kept_name(name), [kept, kept]);
    }
    let long = "ü".repeat(256);
    assert_eq!(kept_name(&long).map(|name| name.chars().count()), [255, 255]);
}

#[test]
fn a_record_keeps_the_files_name_out_of_the_logs() {
    let record = ImportRecord::new("Salary of Ana.docx", FileFormat::Docx, LossReport::default());
    let read = RecordedImport::of(&Primitives(record.registers()));
    for said in [format!("{record:?}"), format!("{read:?}")] {
        assert!(said.contains("Docx") && !said.contains("Salary"), "{said}");
    }
}

/// Must not break: E18.10. The key risk of the limit: claudia says at once that a text fits, and refuses it after the
/// person has typed a name and a password. The longest text, every kind of loss with the longest details and the
/// longest names make a step that the kernel takes, with a third of the room beside the text to spare for new kinds.
/// Workbooks and slides will need more room than that (`doc/open-points.md`).
#[test]
fn must_not_break_the_longest_text_fits_with_the_largest_record() {
    let mut report = LossReport::default();
    for kind in LossKind::ALL {
        for effect in LossEffect::ALL {
            for example in 0..3 {
                report.add(
                    Loss::new(kind, effect)
                        .times(NonZeroU32::MAX)
                        .at(LossSpot::Paragraph(number(u32::MAX - example)))
                        .detailed(&format!("{example}{}", "𝕏".repeat(59))),
                );
            }
        }
    }
    let record = ImportRecord::new(&"𝕏".repeat(255), FileFormat::Docx, report);
    let beside: Vec<Primitive> = record
        .registers()
        .into_iter()
        .chain([set("name", Value::Text("𝕏".repeat(200)))])
        .collect();

    let longest = "x".repeat(EXCHANGE_TEXT_LIMIT - 3);
    let mut step = ExchangeText::new(vec![ExchangeParagraph::new(&longest)])
        .on_page(PageSetup::default().with_page_numbers(true))
        .creating_step()
        .unwrap();
    step.0.extend(beside);
    let mut ana = Replica::new(OpeningId::from_random(u64::MAX));
    let made = ana.create(AuthorId(u64::MAX), u64::MAX, step, &AllowAll).unwrap();
    let beside_the_text = SealedStep::seal(made).bytes.len() - EXCHANGE_TEXT_LIMIT;
    assert!(beside_the_text < 46 * 1024, "{beside_the_text} bytes beside the text");
}

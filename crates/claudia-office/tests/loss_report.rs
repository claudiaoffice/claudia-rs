//! What an import or export loses, as a person reads it (D3242).
#![expect(
    clippy::unwrap_used,
    reason = "the tests, where a number that is 0 is a mistake of theirs"
)]

use std::num::NonZeroU32;

use claudia_office::{FileFormat, Loss, LossEffect, LossKind, LossReport, LossSpot};
use proptest::prelude::*;

fn number(number: u32) -> NonZeroU32 {
    NonZeroU32::new(number).unwrap()
}

fn gone(kind: LossKind) -> Loss {
    Loss::new(kind, LossEffect::Gone)
}

fn changed(kind: LossKind) -> Loss {
    Loss::new(kind, LossEffect::Changed)
}

fn lines(report: &LossReport) -> Vec<(LossEffect, LossKind, u32)> {
    report
        .losses()
        .map(|loss| (loss.effect(), loss.kind(), loss.count().get()))
        .collect()
}

/// The scenario "What is gone comes before what is changed", and board B of mock 1.
#[test]
fn what_is_gone_comes_before_what_is_changed() {
    let report: LossReport = [
        changed(LossKind::Table),
        changed(LossKind::TextLook),
        gone(LossKind::HeaderOrFooter),
        gone(LossKind::Comment).times(number(3)),
    ]
    .into_iter()
    .collect();
    assert_eq!(
        lines(&report),
        vec![
            (LossEffect::Gone, LossKind::Comment, 3),
            (LossEffect::Gone, LossKind::HeaderOrFooter, 1),
            (LossEffect::Changed, LossKind::TextLook, 1),
            (LossEffect::Changed, LossKind::Table, 1),
        ]
    );
}

/// The scenario "Many of one kind are one line".
#[test]
fn many_of_one_kind_are_one_line_with_the_first_spots_and_details() {
    let report: LossReport = (1..=40)
        .rev()
        .map(|at| {
            changed(LossKind::Footnote)
                .at(LossSpot::Paragraph(number(at)))
                .detailed(&format!("note {at:02}"))
        })
        .collect();
    let losses: Vec<&Loss> = report.losses().collect();
    assert_eq!(losses.len(), 1);
    assert_eq!(losses[0].count(), number(40));
    assert_eq!(
        losses[0].spots().collect::<Vec<_>>(),
        [1, 2, 3].map(|at| LossSpot::Paragraph(number(at)))
    );
    assert_eq!(
        losses[0].details().collect::<Vec<_>>(),
        ["note 01", "note 02", "note 03"]
    );
}

/// Something claudia does not know can be gone in one place, and leave its words in another.
#[test]
fn a_kind_that_is_gone_here_and_changed_there_is_two_lines() {
    let mut report = LossReport::default();
    assert!(report.is_empty());
    report.add(changed(LossKind::SomethingUnknown));
    report.add(gone(LossKind::SomethingUnknown));
    assert!(!report.is_empty());
    assert_eq!(
        lines(&report),
        vec![
            (LossEffect::Gone, LossKind::SomethingUnknown, 1),
            (LossEffect::Changed, LossKind::SomethingUnknown, 1),
        ]
    );
}

#[test]
fn a_loss_alone_tells_of_three_spots_and_details_too() {
    let loss = [4, 3, 2, 1].iter().fold(gone(LossKind::Picture), |loss, &at| {
        loss.at(LossSpot::Paragraph(number(at))).detailed(&at.to_string())
    });
    assert_eq!(loss.spots().count(), 3);
    assert_eq!(loss.details().collect::<Vec<_>>(), ["1", "2", "3"]);
}

#[test]
fn a_detail_is_short_and_shows_what_it_is() {
    let details = |detail: &str| -> Vec<String> {
        gone(LossKind::Picture)
            .detailed(detail)
            .details()
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(details(&"ä".repeat(61)), ["ä".repeat(60)]);
    assert_eq!(details("a\n\u{202e}b\u{2066}\u{61c}\u{200e}"), ["ab"]);
    assert_eq!(details("\u{200f}"), Vec::<String>::new());
}

#[test]
fn a_loss_keeps_the_words_of_the_file_out_of_the_logs() {
    let said = format!("{:?}", gone(LossKind::FormField).detailed("Salary of Ana"));
    assert!(said.contains("FormField") && !said.contains("Salary"), "{said}");
}

/// The codes are in documents people keep: one that changes here makes their reports unreadable (D3247).
#[test]
fn the_codes_never_change_and_each_names_one_thing() {
    assert_eq!(
        LossKind::ALL.map(LossKind::code),
        [
            "comment",
            "header-or-footer",
            "macro",
            "picture",
            "drawing",
            "chart",
            "embedded-file",
            "digital-signature",
            "earlier-version",
            "text-look",
            "page-layout",
            "various-pages",
            "unusable-page",
            "page-number",
            "tracked-change",
            "table",
            "form-field",
            "text-box",
            "link",
            "updating-field",
            "formula",
            "symbol",
            "hidden-text",
            "footnote",
            "something-unknown",
        ]
    );
    assert_eq!(LossEffect::ALL.map(LossEffect::code), ["gone", "changed"]);
    assert_eq!(FileFormat::ALL.map(FileFormat::code), ["docx", "odt"]);
    for kind in LossKind::ALL {
        assert_eq!(LossKind::of_code(kind.code()), Some(kind));
    }
    for format in FileFormat::ALL {
        assert_eq!(FileFormat::of_code(format.code()), Some(format));
    }
}

fn any_loss() -> impl Strategy<Value = Loss> {
    let kind = proptest::sample::select(LossKind::ALL.to_vec());
    let effect = proptest::sample::select(LossEffect::ALL.to_vec());
    let count = prop_oneof![1..5_u32, Just(u32::MAX)];
    (kind, effect, count, 1..9_u32, "[a-f]{0,2}").prop_map(|(kind, effect, count, spot, detail)| {
        Loss::new(kind, effect)
            .times(number(count))
            .at(LossSpot::Paragraph(number(spot)))
            .detailed(&detail)
    })
}

proptest! {
    /// Must not break: E18.10. The key risk of the report: a loss that was found is not told, or told twice.
    #[test]
    fn must_not_break_a_report_tells_every_loss_in_whatever_order_they_were_found(
        losses in proptest::collection::vec(any_loss(), 0..40).prop_shuffle()
    ) {
        let report: LossReport = losses.iter().cloned().collect();
        let mut backwards = LossReport::default();
        backwards.extend(losses.iter().rev().cloned());
        prop_assert_eq!(&report, &backwards);
        for effect in LossEffect::ALL {
            for kind in LossKind::ALL {
                let of_line = |loss: &&Loss| loss.kind() == kind && loss.effect() == effect;
                let found: u64 = losses.iter().filter(of_line).map(|loss| u64::from(loss.count().get())).sum();
                let told: Vec<u64> = report.losses().filter(of_line).map(|loss| u64::from(loss.count().get())).collect();
                let expected: Vec<u64> = (found > 0).then_some(found.min(u64::from(u32::MAX))).into_iter().collect();
                prop_assert_eq!(told, expected);
            }
        }
    }
}

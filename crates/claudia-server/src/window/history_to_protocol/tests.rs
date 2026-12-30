use claudia_core::replication::{Dot, OpeningId};

use super::*;

fn dot(counter: u64) -> Dot {
    Dot {
        opening: OpeningId::from_random(7),
        counter,
    }
}

fn line(undoes: Option<Dot>, redoes: bool) -> HistoryLine {
    HistoryLine {
        step: dot(3),
        author_name: Some("Ana".to_owned()),
        time: 0,
        undoes,
        redoes,
        description: LineDescription::Text(StepDescription::Created),
    }
}

#[test]
fn a_time_is_told_in_utc() {
    for (seconds, told) in [
        (0, "1970-01-01T00:00:00Z"),
        (951_782_399, "2000-02-28T23:59:59Z"),
        (951_782_400, "2000-02-29T00:00:00Z"),
        (951_868_800, "2000-03-01T00:00:00Z"),
        (978_307_199, "2000-12-31T23:59:59Z"),
        (1_798_034_592, "2026-12-23T14:03:12Z"),
        (4_107_542_400, "2100-03-01T00:00:00Z"),
        (LAST_SECOND, "9999-12-31T23:59:59Z"),
    ] {
        assert_eq!(utc_time(seconds), told);
    }
}

#[test]
fn a_time_too_late_to_spell_is_the_last_one() {
    assert_eq!(utc_time(u64::MAX), "9999-12-31T23:59:59Z");
}

#[test]
fn a_line_says_whether_its_step_undid_or_redid_another() {
    let done = log_entry(line(None, false));
    assert_eq!((done.origin, done.of), (Origin::Do, None));
    let undone = log_entry(line(Some(dot(2)), false));
    assert_eq!((undone.origin, undone.of), (Origin::Undo, Some(StepId(dot_id(dot(2))))));
    let redone = log_entry(line(Some(dot(2)), true));
    assert_eq!(redone.origin, Origin::Redo);
}

#[test]
fn each_description_is_told_with_its_words() {
    let some = |text: &str, cut| StepWords {
        text: text.to_owned(),
        cut,
    };
    let told = |text: &str, cut| wire::StepWords {
        text: text.to_owned(),
        cut,
    };
    for (described, wired) in [
        (StepDescription::Created, wire::StepDescription::Created {}),
        (
            StepDescription::Typed(some("the", false)),
            wire::StepDescription::Typed {
                words: told("the", false),
            },
        ),
        (
            StepDescription::Deleted(some("a", true)),
            wire::StepDescription::Deleted { words: told("a", true) },
        ),
        (
            StepDescription::Replaced {
                deleted: some("a", false),
                typed: some("b", true),
            },
            wire::StepDescription::Replaced {
                deleted: told("a", false),
                typed: told("b", true),
            },
        ),
        (StepDescription::NewParagraph, wire::StepDescription::NewParagraph {}),
        (
            StepDescription::JoinedParagraphs,
            wire::StepDescription::JoinedParagraphs {},
        ),
        (StepDescription::Merged, wire::StepDescription::Merged {}),
        (StepDescription::Other, wire::StepDescription::Other {}),
    ] {
        assert_eq!(description(LineDescription::Text(described)), wired);
    }
    assert_eq!(
        description(LineDescription::ChangedPage),
        wire::StepDescription::ChangedPage {}
    );
}

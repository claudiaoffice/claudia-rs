//! The lines of the history in protocol 4's words (D3109, D3119): `log`'s entries and `command` events.

use claudia_composes::{StepDescription, StepWords};
use claudia_core::replication::VersionVector;
use claudia_protocol::command_event::{CommandEvent, StepDetail};
use claudia_protocol::ids::{StepId, User};
use claudia_protocol::session::{LogEntry, Origin};
use claudia_protocol::step_description as wire;

use super::host_to_protocol::{dot_id, request_id};
use super::welcome::version;
use crate::host::{HistoryLine, LineDescription, RequestToken};

/// `line` as an entry of `log`.
pub(super) fn log_entry(line: HistoryLine) -> LogEntry {
    LogEntry {
        step: StepId(dot_id(line.step)),
        origin: origin(&line),
        author: line.author_name.map(User),
        time: utc_time(line.time),
        description: description(line.description),
        of: line.undoes.map(|undone| StepId(dot_id(undone))),
        redacted: false,
        original: None,
    }
}

/// `line` as a `command` event, the replica having `version_vector`, caused by the request `cause` names.
pub(super) fn command_event(
    line: HistoryLine,
    version_vector: &VersionVector,
    cause: Option<&RequestToken>,
) -> CommandEvent {
    CommandEvent {
        step: StepId(dot_id(line.step)),
        version: version(version_vector),
        cause: cause.and_then(request_id),
        detail: Some(StepDetail {
            origin: origin(&line),
            author: line.author_name.map(User),
            time: utc_time(line.time),
            description: description(line.description),
        }),
    }
}

fn origin(line: &HistoryLine) -> Origin {
    match (line.undoes, line.redoes) {
        (None, _) => Origin::Do,
        (Some(_), false) => Origin::Undo,
        (Some(_), true) => Origin::Redo,
    }
}

fn description(description: LineDescription) -> wire::StepDescription {
    match description {
        LineDescription::ChangedPage => wire::StepDescription::ChangedPage {},
        LineDescription::Text(text) => text_description(text),
    }
}

fn text_description(description: StepDescription) -> wire::StepDescription {
    match description {
        StepDescription::Created => wire::StepDescription::Created {},
        StepDescription::Typed(typed) => wire::StepDescription::Typed { words: words(typed) },
        StepDescription::Deleted(deleted) => wire::StepDescription::Deleted { words: words(deleted) },
        StepDescription::Replaced { deleted, typed } => wire::StepDescription::Replaced {
            deleted: words(deleted),
            typed: words(typed),
        },
        StepDescription::NewParagraph => wire::StepDescription::NewParagraph {},
        StepDescription::JoinedParagraphs => wire::StepDescription::JoinedParagraphs {},
        StepDescription::Merged => wire::StepDescription::Merged {},
        StepDescription::Other => wire::StepDescription::Other {},
    }
}

fn words(StepWords { text, cut }: StepWords) -> wire::StepWords {
    wire::StepWords { text, cut }
}

/// The last second written, that of the year 9999: a peer may send any number, and a later year has no such spelling.
const LAST_SECOND: u64 = 253_402_300_799;

/// `seconds` since 1970 as a time in UTC, as `2026-12-23T14:03:12Z`.
fn utc_time(seconds: u64) -> String {
    let seconds = seconds.min(LAST_SECOND);
    let (year, month, day) = civil_date(seconds / 86_400);
    let (hour, minute, second) = (seconds / 3600 % 24, seconds / 60 % 60, seconds % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// The year, month and day of the day `days` after 1 January 1970, in the Gregorian calendar. Years are counted from
/// March, so that a leap day is the last of its year (Howard Hinnant's `civil_from_days`).
fn civil_date(days: u64) -> (u64, u64, u64) {
    // From 1 March of the year 0; an era is 400 years, always of 146 097 days.
    let days = days + 719_468;
    let (era, day_of_era) = (days / 146_097, days % 146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = era * 400 + year_of_era + u64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests;

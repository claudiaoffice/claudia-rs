//! The name of a decision file: `<number>-<status>-<applies-to>-<short-description>.md`.

use std::fmt;

/// Where a decision stands; the second part of its file name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The latest word on its topic, in force.
    Current,
    /// Left open, but nothing waits for it; also a proposal the owner has not confirmed.
    Undecided,
    /// Open, and work cannot go on until it is decided.
    Blocking,
    /// No longer in force; the file names its successor.
    Superseded,
}

impl Status {
    /// The status as written in file names and front matter.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Undecided => "undecided",
            Self::Blocking => "blocking",
            Self::Superseded => "superseded",
        }
    }

    fn parse(word: &str) -> Option<Self> {
        [Self::Current, Self::Undecided, Self::Blocking, Self::Superseded]
            .into_iter()
            .find(|status| status.as_str() == word)
    }
}

/// What a decision applies to; the third part of its file name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppliesTo {
    /// claudia composes.
    Composes,
    /// claudia computes.
    Computes,
    /// claudia creates.
    Creates,
    /// More than one app, or none in particular: the kernel, the protocol, the clients.
    All,
}

impl AppliesTo {
    /// The scope as written in file names and front matter.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Composes => "composes",
            Self::Computes => "computes",
            Self::Creates => "creates",
            Self::All => "all",
        }
    }

    fn parse(word: &str) -> Option<Self> {
        [Self::Composes, Self::Computes, Self::Creates, Self::All]
            .into_iter()
            .find(|scope| scope.as_str() == word)
    }
}

/// A decision file name taken apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileName {
    /// The decision's number, cited as `D<number>`.
    pub number: u32,
    /// Where the decision stands.
    pub status: Status,
    /// What the decision applies to.
    pub applies_to: AppliesTo,
}

/// Why a file name does not follow the pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameProblem {
    /// The name does not end in `.md`.
    NotMarkdown,
    /// The number is missing or not four digits.
    BadNumber,
    /// The status is not one of current, undecided, blocking, superseded.
    UnknownStatus,
    /// The scope is not one of composes, computes, creates, all.
    UnknownScope,
    /// The short description is missing or not lowercase words joined by hyphens.
    BadDescription,
}

impl fmt::Display for NameProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotMarkdown => "does not end in .md",
            Self::BadNumber => "does not start with a four-digit number",
            Self::UnknownStatus => "has no status of current, undecided, blocking or superseded",
            Self::UnknownScope => "applies to none of composes, computes, creates or all",
            Self::BadDescription => "has no short description in lowercase words joined by hyphens",
        })
    }
}

/// Takes a decision's file name apart.
///
/// # Errors
///
/// Returns the first part of the name that does not follow the pattern.
pub fn parse(name: &str) -> Result<FileName, NameProblem> {
    let stem = name.strip_suffix(".md").ok_or(NameProblem::NotMarkdown)?;
    let mut parts = stem.splitn(4, '-');
    let number = parse_number(parts.next())?;
    let status = parts.next().and_then(Status::parse).ok_or(NameProblem::UnknownStatus)?;
    let applies_to = parts
        .next()
        .and_then(AppliesTo::parse)
        .ok_or(NameProblem::UnknownScope)?;
    let description = parts.next().ok_or(NameProblem::BadDescription)?;
    if !is_short_description(description) {
        return Err(NameProblem::BadDescription);
    }
    Ok(FileName {
        number,
        status,
        applies_to,
    })
}

fn parse_number(part: Option<&str>) -> Result<u32, NameProblem> {
    match part {
        Some(digits) if digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_digit()) => {
            digits.parse().map_err(|_| NameProblem::BadNumber)
        }
        _ => Err(NameProblem::BadNumber),
    }
}

fn is_short_description(text: &str) -> bool {
    text.split('-')
        .all(|word| !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_a_well_formed_name_apart() {
        let name = parse("0177-current-all-shared-object-layer-body-anchor.md").unwrap();
        assert_eq!(
            name,
            FileName {
                number: 177,
                status: Status::Current,
                applies_to: AppliesTo::All
            }
        );
    }

    #[test]
    fn reads_every_status_and_scope() {
        assert_eq!(parse("3000-undecided-composes-x.md").unwrap().status, Status::Undecided);
        assert_eq!(parse("3000-blocking-computes-x.md").unwrap().status, Status::Blocking);
        assert_eq!(
            parse("3000-superseded-creates-x.md").unwrap().applies_to,
            AppliesTo::Creates
        );
        assert_eq!(
            parse("3000-current-computes-x.md").unwrap().applies_to,
            AppliesTo::Computes
        );
    }

    #[test]
    fn says_what_is_wrong_with_a_name() {
        let said: Vec<_> = [
            NameProblem::NotMarkdown,
            NameProblem::BadNumber,
            NameProblem::UnknownStatus,
            NameProblem::UnknownScope,
            NameProblem::BadDescription,
        ]
        .iter()
        .map(ToString::to_string)
        .collect();
        assert_eq!(said[0], "does not end in .md");
        assert!(said[1].contains("four-digit number"));
        assert!(said[2].contains("current, undecided, blocking or superseded"));
        assert!(said[3].contains("composes, computes, creates or all"));
        assert!(said[4].contains("short description"));
    }

    #[test]
    fn refuses_a_name_that_is_not_markdown() {
        assert_eq!(parse("3000-current-all-x.txt"), Err(NameProblem::NotMarkdown));
    }

    #[test]
    fn refuses_a_number_without_leading_zeros() {
        assert_eq!(parse("177-current-all-x.md"), Err(NameProblem::BadNumber));
        assert_eq!(parse("30a0-current-all-x.md"), Err(NameProblem::BadNumber));
    }

    #[test]
    fn refuses_an_unknown_status_or_scope() {
        assert_eq!(parse("3000-accepted-all-x.md"), Err(NameProblem::UnknownStatus));
        assert_eq!(parse("3000-current-server-x.md"), Err(NameProblem::UnknownScope));
    }

    #[test]
    fn refuses_a_missing_or_badly_written_description() {
        assert_eq!(parse("3000-current-all.md"), Err(NameProblem::BadDescription));
        assert_eq!(
            parse("3000-current-all-Shared-Layer.md"),
            Err(NameProblem::BadDescription)
        );
        assert_eq!(
            parse("3000-current-all-double--hyphen.md"),
            Err(NameProblem::BadDescription)
        );
    }
}

//! The decision-log check of the gate (coding standards §8): file names follow the pattern, the front matter agrees
//! with the name, no number is used twice, every number was handed out or imported, supersede links go both ways,
//! and every decision cited exists.

pub mod citations;
pub mod file_name;
pub mod front_matter;
pub mod repo;

use std::collections::BTreeMap;
use std::fmt;
use std::ops::RangeInclusive;

use front_matter::FrontMatter;

/// Numbers below this belong to the Python predecessor: citing one that is not in the log is allowed.
pub const FIRST_OWN_NUMBER: u32 = 3000;

/// A file in `doc/decisions/` that holds a decision.
#[derive(Debug, Clone)]
pub struct DecisionFile {
    /// The file name, without its folder.
    pub name: String,
    /// The whole text of the file.
    pub text: String,
}

/// A text file of the repository that may cite decisions.
#[derive(Debug, Clone)]
pub struct Source {
    /// The path from the repository's root.
    pub path: String,
    /// The whole text of the file.
    pub text: String,
}

/// One thing the decision log gets wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    /// The file name does not follow the pattern.
    BadName {
        /// The file.
        file: String,
        /// What is wrong with the name.
        problem: file_name::NameProblem,
    },
    /// The file has no front matter.
    NoFrontMatter {
        /// The file.
        file: String,
    },
    /// The front matter says something else than the file name.
    Disagrees {
        /// The file.
        file: String,
        /// The field of the front matter: id, status or applies-to.
        field: &'static str,
    },
    /// Two files have the same number.
    NumberTwice {
        /// The number.
        number: u32,
    },
    /// The number was neither handed out in `ranges.md` nor imported from the predecessor.
    NotHandedOut {
        /// The file.
        file: String,
    },
    /// A superseded decision names no successor.
    NoSuccessor {
        /// The file.
        file: String,
    },
    /// One decision names another as superseding or superseded, and the other does not name it back.
    OneWayLink {
        /// The decision that names the other.
        from: u32,
        /// The decision named.
        to: u32,
    },
    /// A decision of our own is cited, or linked to, and does not exist.
    UnknownDecision {
        /// Where it is cited.
        path: String,
        /// The number cited.
        number: u32,
    },
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadName { file, problem } => write!(f, "{file}: the name {problem}"),
            Self::NoFrontMatter { file } => write!(f, "{file}: no front matter between two --- lines"),
            Self::Disagrees { file, field } => write!(f, "{file}: the front matter's {field} differs from the name"),
            Self::NumberTwice { number } => write!(f, "D{number} is used by more than one file"),
            Self::NotHandedOut { file } => {
                write!(f, "{file}: the number is in no range of ranges.md and is not imported")
            }
            Self::NoSuccessor { file } => write!(f, "{file}: superseded, but superseded-by names no decision"),
            Self::OneWayLink { from, to } => write!(f, "D{from} links to D{to}, but D{to} does not link back"),
            Self::UnknownDecision { path, number } => write!(f, "{path}: cites D{number}, which does not exist"),
        }
    }
}

/// Checks the decision log: its files, the ranges handed out in `ranges_md`, and the citations in `sources`.
#[must_use]
pub fn check(decisions: &[DecisionFile], ranges_md: &str, sources: &[Source]) -> Vec<Finding> {
    let mut findings = Vec::new();
    let log: Vec<Decision> = decisions.iter().filter_map(|file| read(file, &mut findings)).collect();
    let handed_out = handed_out(ranges_md);
    findings.extend(log.iter().filter_map(|decision| not_handed_out(decision, &handed_out)));
    findings.extend(numbers_twice(&log));
    findings.extend(log.iter().flat_map(|decision| link_findings(decision, &log)));
    findings.extend(sources.iter().flat_map(|source| unknown_citations(source, &log)));
    findings
}

/// The ranges in the rows of the table in `ranges.md`; prose that names a range hands nothing out.
fn handed_out(ranges_md: &str) -> Vec<RangeInclusive<u32>> {
    ranges_md
        .lines()
        .filter(|line| line.trim_start().starts_with('|'))
        .flat_map(citations::ranges)
        .collect()
}

/// A decision file that has a well-formed name and front matter.
struct Decision {
    file: String,
    name: file_name::FileName,
    front: front_matter::FrontMatter,
}

fn read(file: &DecisionFile, findings: &mut Vec<Finding>) -> Option<Decision> {
    let name = match file_name::parse(&file.name) {
        Ok(name) => name,
        Err(problem) => {
            findings.push(Finding::BadName {
                file: file.name.clone(),
                problem,
            });
            return None;
        }
    };
    let Some(front) = front_matter::parse(&file.text) else {
        findings.push(Finding::NoFrontMatter {
            file: file.name.clone(),
        });
        return None;
    };
    let decision = Decision {
        file: file.name.clone(),
        name,
        front,
    };
    findings.extend(disagreements(&decision));
    Some(decision)
}

fn disagreements(decision: &Decision) -> impl Iterator<Item = Finding> + '_ {
    let FrontMatter {
        id, status, applies_to, ..
    } = &decision.front;
    [
        ("id", *id == Some(decision.name.number)),
        ("status", status.as_deref() == Some(decision.name.status.as_str())),
        (
            "applies-to",
            applies_to.as_deref() == Some(decision.name.applies_to.as_str()),
        ),
    ]
    .into_iter()
    .filter(|(_, agrees)| !agrees)
    .map(|(field, _)| Finding::Disagrees {
        file: decision.file.clone(),
        field,
    })
}

fn not_handed_out(decision: &Decision, handed_out: &[RangeInclusive<u32>]) -> Option<Finding> {
    let number = decision.name.number;
    let imported = decision.front.imported_from.is_some() && number < FIRST_OWN_NUMBER;
    let in_a_range = handed_out.iter().any(|range| range.contains(&number));
    (!imported && !in_a_range).then(|| Finding::NotHandedOut {
        file: decision.file.clone(),
    })
}

fn numbers_twice(log: &[Decision]) -> Vec<Finding> {
    let mut seen = BTreeMap::new();
    for decision in log {
        *seen.entry(decision.name.number).or_insert(0_u32) += 1;
    }
    seen.into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(number, _)| Finding::NumberTwice { number })
        .collect()
}

fn link_findings<'a>(decision: &'a Decision, log: &'a [Decision]) -> impl Iterator<Item = Finding> + 'a {
    let number = decision.name.number;
    let no_successor = (decision.name.status == file_name::Status::Superseded
        && decision.front.superseded_by.is_empty())
    .then(|| Finding::NoSuccessor {
        file: decision.file.clone(),
    });
    let backward = decision
        .front
        .superseded_by
        .iter()
        .map(move |&to| (to, Link::SupersededBy));
    let forward = decision.front.supersedes.iter().map(move |&to| (to, Link::Supersedes));
    no_successor.into_iter().chain(
        forward
            .chain(backward)
            .filter_map(move |(to, link)| check_link(decision, number, to, link, log)),
    )
}

#[derive(Clone, Copy)]
enum Link {
    Supersedes,
    SupersededBy,
}

fn check_link(decision: &Decision, from: u32, to: u32, link: Link, log: &[Decision]) -> Option<Finding> {
    let Some(other) = log.iter().find(|candidate| candidate.name.number == to) else {
        return (to >= FIRST_OWN_NUMBER).then(|| Finding::UnknownDecision {
            path: log_path(&decision.file),
            number: to,
        });
    };
    let named_back = match link {
        Link::Supersedes => &other.front.superseded_by,
        Link::SupersededBy => &other.front.supersedes,
    };
    (!named_back.contains(&from)).then_some(Finding::OneWayLink { from, to })
}

fn unknown_citations<'a>(source: &'a Source, log: &'a [Decision]) -> impl Iterator<Item = Finding> + 'a {
    citations::cited(&source.text)
        .into_iter()
        .filter(move |&number| number >= FIRST_OWN_NUMBER && !log.iter().any(|d| d.name.number == number))
        .map(|number| Finding::UnknownDecision {
            path: source.path.clone(),
            number,
        })
}

fn log_path(file: &str) -> String {
    format!("doc/decisions/{file}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const RANGES: &str = "| D3000–D3019 | E18.0 M0 Groundwork | 2026-12-15 | open |\n";

    fn decision(name: &str, front: &str) -> DecisionFile {
        DecisionFile {
            name: name.to_owned(),
            text: format!("---\n{front}\n---\n\n# Title\n"),
        }
    }

    fn own(number: u32, status: &str, links: &str) -> DecisionFile {
        decision(
            &format!("{number:04}-{status}-all-a-decision.md"),
            &format!("id: D{number}\nstatus: {status}\napplies-to: all\n{links}"),
        )
    }

    fn source(text: &str) -> Source {
        Source {
            path: "crates/core/src/lib.rs".to_owned(),
            text: text.to_owned(),
        }
    }

    #[test]
    fn finds_nothing_wrong_with_a_sound_log() {
        let log = [
            own(3000, "superseded", "superseded-by: [D3001]"),
            own(3001, "current", "supersedes: [D3000, D44]"),
            decision(
                "0045-current-all-old.md",
                "id: D45\nstatus: current\napplies-to: all\nimported-from: claudia@52af93e",
            ),
        ];
        assert_eq!(
            check(&log, RANGES, &[source("// D3001, D45 and D12, the predecessor's")]),
            vec![]
        );
    }

    #[test]
    fn reports_a_badly_named_file() {
        let findings = check(&[decision("3000-current-all.md", "id: D3000")], RANGES, &[]);
        assert_eq!(
            findings,
            vec![Finding::BadName {
                file: "3000-current-all.md".to_owned(),
                problem: file_name::NameProblem::BadDescription
            }]
        );
    }

    #[test]
    fn reports_a_file_without_front_matter() {
        let log = [DecisionFile {
            name: "3000-current-all-x.md".to_owned(),
            text: "# D3000\n".to_owned(),
        }];
        assert_eq!(
            check(&log, RANGES, &[]),
            vec![Finding::NoFrontMatter {
                file: "3000-current-all-x.md".to_owned()
            }]
        );
    }

    #[test]
    fn reports_front_matter_that_disagrees_with_the_name() {
        let file = "3000-current-all-x.md";
        let log = [decision(file, "id: D3001\nstatus: undecided\napplies-to: composes")];
        let fields: Vec<_> = check(&log, RANGES, &[])
            .into_iter()
            .filter_map(|finding| match finding {
                Finding::Disagrees { field, .. } => Some(field),
                _ => None,
            })
            .collect();
        assert_eq!(fields, vec!["id", "status", "applies-to"]);
    }

    #[test]
    fn reports_a_number_used_twice() {
        let mut twin = own(3000, "current", "");
        twin.name = "3000-current-all-another-decision.md".to_owned();
        assert_eq!(
            check(&[own(3000, "current", ""), twin], RANGES, &[]),
            vec![Finding::NumberTwice { number: 3000 }]
        );
    }

    #[test]
    fn reports_a_number_that_was_not_handed_out() {
        assert_eq!(
            check(&[own(3020, "current", "")], RANGES, &[]),
            vec![Finding::NotHandedOut {
                file: "3020-current-all-a-decision.md".to_owned()
            }]
        );
    }

    #[test]
    fn does_not_let_an_import_take_a_number_of_our_own() {
        let log = [own(3005, "current", "imported-from: claudia@52af93e")];
        assert_eq!(
            check(&log, "", &[]),
            vec![Finding::NotHandedOut {
                file: "3005-current-all-a-decision.md".to_owned()
            }]
        );
    }

    #[test]
    fn takes_handed_out_ranges_only_from_the_table() {
        let ranges = "The transition uses D3000–D3500.\n\n| D3000–D3019 | E18.0 | 2026-12-15 | open |\n";
        assert_eq!(
            check(&[own(3400, "current", "")], ranges, &[]),
            vec![Finding::NotHandedOut {
                file: "3400-current-all-a-decision.md".to_owned()
            }]
        );
    }

    #[test]
    fn lets_an_import_keep_numbers_below_our_own_only() {
        let imported = |number| own(number, "current", "imported-from: claudia@52af93e");
        assert_eq!(check(&[imported(FIRST_OWN_NUMBER - 1)], "", &[]), vec![]);
        assert_eq!(check(&[imported(FIRST_OWN_NUMBER)], "", &[]).len(), 1);
    }

    #[test]
    fn says_what_is_wrong_and_where() {
        let said = |finding: Finding| finding.to_string();
        assert_eq!(
            said(Finding::BadName {
                file: "x.md".to_owned(),
                problem: file_name::NameProblem::NotMarkdown
            }),
            "x.md: the name does not end in .md"
        );
        assert_eq!(
            said(Finding::NoFrontMatter {
                file: "x.md".to_owned()
            }),
            "x.md: no front matter between two --- lines"
        );
        assert_eq!(
            said(Finding::Disagrees {
                file: "x.md".to_owned(),
                field: "id"
            }),
            "x.md: the front matter's id differs from the name"
        );
        assert_eq!(
            said(Finding::NumberTwice { number: 3000 }),
            "D3000 is used by more than one file"
        );
        assert_eq!(
            said(Finding::NotHandedOut {
                file: "x.md".to_owned()
            }),
            "x.md: the number is in no range of ranges.md and is not imported"
        );
        assert_eq!(
            said(Finding::NoSuccessor {
                file: "x.md".to_owned()
            }),
            "x.md: superseded, but superseded-by names no decision"
        );
        assert_eq!(
            said(Finding::OneWayLink { from: 3001, to: 3000 }),
            "D3001 links to D3000, but D3000 does not link back"
        );
        assert_eq!(
            said(Finding::UnknownDecision {
                path: "a.rs".to_owned(),
                number: 3007
            }),
            "a.rs: cites D3007, which does not exist"
        );
    }

    #[test]
    fn reports_a_superseded_decision_without_successor() {
        assert_eq!(
            check(&[own(3000, "superseded", "")], RANGES, &[]),
            vec![Finding::NoSuccessor {
                file: "3000-superseded-all-a-decision.md".to_owned()
            }]
        );
    }

    #[test]
    fn reports_supersede_links_that_go_one_way() {
        let log = [
            own(3000, "superseded", "superseded-by: [D3001]"),
            own(3001, "current", ""),
        ];
        assert_eq!(
            check(&log, RANGES, &[]),
            vec![Finding::OneWayLink { from: 3000, to: 3001 }]
        );
        let log = [own(3000, "current", ""), own(3001, "current", "supersedes: [D3000]")];
        assert_eq!(
            check(&log, RANGES, &[]),
            vec![Finding::OneWayLink { from: 3001, to: 3000 }]
        );
    }

    #[test]
    fn reports_a_link_to_a_decision_of_our_own_that_does_not_exist() {
        let log = [own(3001, "current", "supersedes: [D3002]")];
        assert_eq!(
            check(&log, RANGES, &[]),
            vec![Finding::UnknownDecision {
                path: "doc/decisions/3001-current-all-a-decision.md".to_owned(),
                number: 3002
            }]
        );
    }

    #[test]
    fn reports_a_citation_of_a_decision_of_our_own_that_does_not_exist() {
        assert_eq!(
            check(&[], RANGES, &[source("// D3007")]),
            vec![Finding::UnknownDecision {
                path: "crates/core/src/lib.rs".to_owned(),
                number: 3007
            }]
        );
    }

    #[test]
    fn accepts_citations_of_the_predecessor_and_of_ranges() {
        assert_eq!(
            check(&[], RANGES, &[source("D45, D2999 and the block D3000–D3019")]),
            vec![]
        );
    }
}

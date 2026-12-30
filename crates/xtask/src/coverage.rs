//! Coverage floors (coding standards §2, §9): each crate's line coverage, measured by `cargo llvm-cov`, against the
//! floor stored for it in `coverage.toml`. Floors may only go up; review sees to that.

use std::collections::BTreeMap;
use std::fmt;

use serde::Deserialize;

/// The file of floors, from the repository's root.
pub const FLOORS_FILE: &str = "coverage.toml";

/// Lines of one crate: how many count, how many the tests ran.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Lines {
    /// Lines that count for coverage.
    pub count: u64,
    /// Of those, the lines the tests ran.
    pub covered: u64,
}

impl Lines {
    /// The share of lines covered, in percent; an empty crate counts as fully covered.
    #[must_use]
    pub fn percent(self) -> f64 {
        if self.count == 0 {
            return 100.0;
        }
        #[expect(clippy::cast_precision_loss, reason = "line counts stay far below 2^52")]
        let share = self.covered as f64 / self.count as f64;
        share * 100.0
    }
}

/// A crate that does not meet the coverage rules.
#[derive(Debug, Clone, PartialEq)]
pub enum Shortfall {
    /// The crate's coverage is below its floor.
    BelowFloor {
        /// The crate.
        krate: String,
        /// Its coverage, in percent.
        measured: f64,
        /// Its floor, in percent.
        floor: f64,
    },
    /// The crate has no floor in `coverage.toml`.
    NoFloor {
        /// The crate.
        krate: String,
    },
    /// `coverage.toml` has a floor for a crate that was not measured: renamed, removed, or without tests.
    NotMeasured {
        /// The crate.
        krate: String,
    },
}

impl fmt::Display for Shortfall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BelowFloor { krate, measured, floor } => {
                write!(
                    f,
                    "{krate}: {measured:.1}% of lines covered, below its floor of {floor:.1}%"
                )
            }
            Self::NoFloor { krate } => write!(f, "{krate}: no floor in {FLOORS_FILE}"),
            Self::NotMeasured { krate } => write!(f, "{krate}: has a floor in {FLOORS_FILE}, but was not measured"),
        }
    }
}

/// Why the coverage could not be checked.
#[derive(Debug)]
pub enum CoverageError {
    /// The summary of `cargo llvm-cov` could not be read.
    Summary(serde_json::Error),
    /// `coverage.toml` could not be read.
    Floors(toml::de::Error),
}

impl fmt::Display for CoverageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Summary(error) => write!(f, "cannot read the coverage summary: {error}"),
            Self::Floors(error) => write!(f, "cannot read {FLOORS_FILE}: {error}"),
        }
    }
}

impl std::error::Error for CoverageError {}

/// The lines of each crate under `crates/`, from the JSON summary that `cargo llvm-cov --json --summary-only` writes.
///
/// # Errors
///
/// Fails when the summary is not such JSON.
pub fn per_crate(summary: &str) -> Result<BTreeMap<String, Lines>, CoverageError> {
    let summary: Summary = serde_json::from_str(summary).map_err(CoverageError::Summary)?;
    let mut crates = BTreeMap::<String, Lines>::new();
    for file in summary.data.iter().flat_map(|export| &export.files) {
        if let Some(krate) = crate_of(&file.filename) {
            let lines = crates.entry(krate).or_default();
            lines.count += file.summary.lines.count;
            lines.covered += file.summary.lines.covered;
        }
    }
    Ok(crates)
}

/// The crate a source file belongs to: the folder after `crates/`.
fn crate_of(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    let (_, inside) = path.rsplit_once("/crates/")?;
    inside.split_once('/').map(|(krate, _)| krate.to_owned())
}

/// The crates whose coverage breaks the rules, given the floors as written in `coverage.toml`.
///
/// # Errors
///
/// Fails when the floors are not such TOML.
pub fn shortfalls(measured: &BTreeMap<String, Lines>, floors: &str) -> Result<Vec<Shortfall>, CoverageError> {
    shortfalls_on(std::env::consts::OS, measured, floors)
}

/// As [`shortfalls`], measured on `system`: a crate that `coverage.toml` says is for another one is empty there.
fn shortfalls_on(
    system: &str,
    measured: &BTreeMap<String, Lines>,
    floors: &str,
) -> Result<Vec<Shortfall>, CoverageError> {
    let floors: Floors = toml::from_str(floors).map_err(CoverageError::Floors)?;
    let not_measured = floors
        .floors
        .keys()
        .filter(|krate| !measured.contains_key(*krate))
        .filter(|krate| floors.only_on.get(*krate).is_none_or(|only| only == system))
        .map(|krate| Shortfall::NotMeasured { krate: krate.clone() });
    Ok(measured
        .iter()
        .filter_map(|(krate, lines)| match floors.floors.get(krate) {
            None => Some(Shortfall::NoFloor { krate: krate.clone() }),
            Some(&floor) if lines.percent() < floor => Some(Shortfall::BelowFloor {
                krate: krate.clone(),
                measured: lines.percent(),
                floor,
            }),
            Some(_) => None,
        })
        .chain(not_measured)
        .collect())
}

#[derive(Deserialize)]
struct Summary {
    data: Vec<Export>,
}

#[derive(Deserialize)]
struct Export {
    files: Vec<File>,
}

#[derive(Deserialize)]
struct File {
    filename: String,
    summary: FileSummary,
}

#[derive(Deserialize)]
struct FileSummary {
    lines: LineCounts,
}

#[derive(Deserialize)]
struct LineCounts {
    count: u64,
    covered: u64,
}

#[derive(Deserialize)]
struct Floors {
    floors: BTreeMap<String, f64>,
    /// The crates that are empty on every system but one, and that one.
    #[serde(default)]
    only_on: BTreeMap<String, String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUMMARY: &str = r#"{"data":[{"files":[
        {"filename":"/home/a/claudia-rs/crates/xtask/src/lib.rs","summary":{"lines":{"count":10,"covered":9}}},
        {"filename":"/home/a/claudia-rs/crates/xtask/src/gate.rs","summary":{"lines":{"count":10,"covered":8}}},
        {"filename":"C:\\a\\claudia-rs\\crates\\claudia-core\\src\\lib.rs","summary":{"lines":{"count":4,"covered":4}}},
        {"filename":"/home/a/.cargo/registry/src/serde/lib.rs","summary":{"lines":{"count":7,"covered":0}}}
    ]}]}"#;

    fn lines(count: u64, covered: u64) -> Lines {
        Lines { count, covered }
    }

    #[test]
    fn adds_up_the_lines_of_each_crate_and_leaves_out_other_files() {
        let measured = per_crate(SUMMARY).unwrap();
        assert_eq!(measured.get("xtask"), Some(&lines(20, 17)));
        assert_eq!(measured.get("claudia-core"), Some(&lines(4, 4)));
        assert_eq!(measured.len(), 2);
    }

    #[test]
    fn refuses_a_summary_that_is_not_one() {
        assert!(matches!(per_crate("{}"), Err(CoverageError::Summary(_))));
    }

    #[test]
    fn gives_the_share_of_covered_lines() {
        assert!((lines(20, 17).percent() - 85.0).abs() < 1e-9);
        assert!((lines(0, 0).percent() - 100.0).abs() < 1e-9);
    }

    #[test]
    fn accepts_coverage_at_or_above_the_floor() {
        let measured = BTreeMap::from([("xtask".to_owned(), lines(20, 17))]);
        assert_eq!(shortfalls(&measured, "[floors]\nxtask = 85.0\n").unwrap(), vec![]);
    }

    #[test]
    fn reports_coverage_below_the_floor() {
        let measured = BTreeMap::from([("xtask".to_owned(), lines(20, 17))]);
        assert_eq!(
            shortfalls(&measured, "[floors]\nxtask = 85.5\n").unwrap(),
            vec![Shortfall::BelowFloor {
                krate: "xtask".to_owned(),
                measured: 85.0,
                floor: 85.5
            }]
        );
    }

    #[test]
    fn reports_a_crate_without_floor() {
        let measured = BTreeMap::from([("claudia-core".to_owned(), lines(4, 4))]);
        assert_eq!(
            shortfalls(&measured, "[floors]\n").unwrap(),
            vec![Shortfall::NoFloor {
                krate: "claudia-core".to_owned()
            }]
        );
    }

    #[test]
    fn reports_a_floor_whose_crate_was_not_measured() {
        let measured = BTreeMap::from([("xtask".to_owned(), lines(4, 4))]);
        assert_eq!(
            shortfalls(&measured, "[floors]\nxtask = 85.0\nclaudia-core = 90.0\n").unwrap(),
            vec![Shortfall::NotMeasured {
                krate: "claudia-core".to_owned()
            }]
        );
    }

    #[test]
    fn a_crate_for_one_system_is_missed_on_that_one_only() {
        let floors = "[floors]\nclaudia-linux = 98.0\n[only_on]\nclaudia-linux = \"linux\"\n";
        let missing = |system| shortfalls_on(system, &BTreeMap::new(), floors).unwrap().len();
        assert_eq!((missing("linux"), missing("windows")), (1, 0));
    }

    #[test]
    fn says_what_is_wrong_with_the_coverage() {
        let below = Shortfall::BelowFloor {
            krate: "a".to_owned(),
            measured: 85.04,
            floor: 90.0,
        };
        assert_eq!(below.to_string(), "a: 85.0% of lines covered, below its floor of 90.0%");
        assert_eq!(
            Shortfall::NoFloor { krate: "a".to_owned() }.to_string(),
            "a: no floor in coverage.toml"
        );
        assert_eq!(
            Shortfall::NotMeasured { krate: "a".to_owned() }.to_string(),
            "a: has a floor in coverage.toml, but was not measured"
        );
        assert!(
            per_crate("{}")
                .unwrap_err()
                .to_string()
                .starts_with("cannot read the coverage summary: ")
        );
        assert!(
            shortfalls(&BTreeMap::new(), "x")
                .unwrap_err()
                .to_string()
                .starts_with("cannot read coverage.toml: ")
        );
    }

    #[test]
    fn refuses_floors_that_are_not_toml() {
        assert!(matches!(
            shortfalls(&BTreeMap::new(), "floors = ["),
            Err(CoverageError::Floors(_))
        ));
    }
}

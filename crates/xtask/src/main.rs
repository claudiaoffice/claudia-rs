//! `cargo xtask <task>`: `gate` runs every check a patch must pass; `decisions` checks the decision log alone.

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use xtask::gate::{self, Step};
use xtask::runner::ProcessRunner;

const USAGE: &str = "usage: cargo xtask gate | cargo xtask decisions";

fn main() -> ExitCode {
    let steps = match std::env::args().nth(1).as_deref() {
        Some("gate") => gate::steps(),
        Some("decisions") => vec![Step::DecisionLog],
        _ => return finish(&format!("{USAGE}\n"), false),
    };
    let report = gate::run(&steps, &mut ProcessRunner::new(repository_root()));
    finish(&report.to_string(), report.passed())
}

/// The checkout this program was built in: two folders above the crate.
fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn finish(text: &str, passed: bool) -> ExitCode {
    let _ = io::stdout().lock().write_all(text.as_bytes());
    if passed { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_repository_root() {
        assert!(repository_root().join("doc/decisions/ranges.md").is_file());
    }

    #[test]
    fn exits_with_failure_when_a_step_failed() {
        let report = gate::Report(vec![("lints", gate::Outcome::Failed("x".to_owned()))]);
        assert_eq!(finish("", report.passed()), ExitCode::FAILURE);
        assert_eq!(finish("", true), ExitCode::SUCCESS);
    }
}

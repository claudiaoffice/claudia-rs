//! `cargo xtask <task>`: `gate` runs every check a patch must pass; `decisions` checks the decision log alone;
//! `layering` checks which crate depends on which; `mappings` checks what the mapping crates pass over; `npm-audit` audits the npm folders; `protocol` writes the schema of
//! protocol 4 from its Rust types.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use xtask::gate::{self, Step};
use xtask::runner::ProcessRunner;

const USAGE: &str = "usage: cargo xtask gate | cargo xtask decisions | cargo xtask layering | cargo xtask mappings | cargo xtask npm-audit | cargo xtask protocol";

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("protocol") {
        return write_protocol_schema(&repository_root());
    }
    let Some(steps) = steps_for(std::env::args().nth(1).as_deref()) else {
        return finish(&format!("{USAGE}\n"), false);
    };
    let report = gate::run(&steps, &mut ProcessRunner::new(repository_root()));
    finish(&report.to_string(), report.passed())
}

/// The steps a task runs; `None` for a task that does not exist.
fn steps_for(task: Option<&str>) -> Option<Vec<Step>> {
    match task {
        Some("gate") => Some(gate::steps()),
        Some("decisions") => Some(vec![Step::DecisionLog]),
        Some("layering") => Some(vec![Step::Layering]),
        Some("mappings") => Some(vec![Step::Mappings]),
        Some("npm-audit") => Some(vec![Step::NpmAudit]),
        _ => None,
    }
}

fn write_protocol_schema(root: &Path) -> ExitCode {
    match xtask::protocol::write_schema(root) {
        Ok(path) => finish(&format!("wrote {}\n", path.display()), true),
        Err(error) => finish(&format!("could not write the schema: {error}\n"), false),
    }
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
    fn runs_the_steps_of_the_task_asked_for() {
        assert_eq!(steps_for(Some("gate")), Some(gate::steps()));
        assert_eq!(steps_for(Some("decisions")), Some(vec![Step::DecisionLog]));
        assert_eq!(steps_for(Some("layering")), Some(vec![Step::Layering]));
        assert_eq!(steps_for(Some("mappings")), Some(vec![Step::Mappings]));
        assert_eq!(steps_for(Some("npm-audit")), Some(vec![Step::NpmAudit]));
        assert_eq!(steps_for(Some("gates")), None);
        assert_eq!(steps_for(None), None);
    }

    #[test]
    fn finds_the_repository_root() {
        assert!(repository_root().join("doc/decisions/ranges.md").is_file());
    }

    #[test]
    fn writes_the_protocol_schema_and_fails_when_it_cannot() {
        let root = xtask::protocol::TempRoot::new("main");
        assert_eq!(
            write_protocol_schema(root.path()),
            ExitCode::FAILURE,
            "doc/protocol/ is missing"
        );
        std::fs::create_dir_all(root.path().join("doc/protocol")).unwrap();
        assert_eq!(write_protocol_schema(root.path()), ExitCode::SUCCESS);
        assert!(root.path().join(claudia_protocol::SCHEMA_PATH).is_file());
    }

    #[test]
    fn exits_with_failure_when_a_step_failed() {
        let report = gate::Report(vec![("lints", gate::Outcome::Failed("x".to_owned()))]);
        assert_eq!(finish("", report.passed()), ExitCode::FAILURE);
        assert_eq!(finish("", true), ExitCode::SUCCESS);
    }
}

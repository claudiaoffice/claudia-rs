//! Runs the gate's steps for real: programs as child processes, the coverage and decision checks in this process.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::coverage;
use crate::decisions;
use crate::gate::{COVERAGE_SUMMARY, Outcome, Runner, Step};

/// Runs steps in the checkout at its root.
#[derive(Debug, Clone)]
pub struct ProcessRunner {
    root: PathBuf,
}

impl ProcessRunner {
    /// A runner for the checkout at `root`.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
}

impl Runner for ProcessRunner {
    fn run(&mut self, step: &Step) -> Outcome {
        match step {
            Step::Command {
                program,
                args,
                env,
                install,
                ..
            } => run_program(&self.root, program, args, env, *install),
            Step::CoverageFloors => coverage_floors(&self.root),
            Step::DecisionLog => decision_log(&self.root),
        }
    }
}

fn run_program(root: &Path, program: &str, args: &[&str], env: &[(&str, &str)], install: Option<&str>) -> Outcome {
    let status = Command::new(program)
        .args(args)
        .envs(env.iter().copied())
        .current_dir(root)
        .status();
    match status {
        Ok(status) if status.success() => Outcome::Passed,
        Ok(status) => Outcome::Failed(with_install_hint(format!("{program} ended with {status}"), install)),
        Err(error) => Outcome::Failed(with_install_hint(format!("cannot start {program}: {error}"), install)),
    }
}

fn with_install_hint(reason: String, install: Option<&str>) -> String {
    match install {
        Some(command) => format!("{reason} (if a tool is missing: {command})"),
        None => reason,
    }
}

fn coverage_floors(root: &Path) -> Outcome {
    let read = |path: &str| fs::read_to_string(root.join(path)).map_err(|error| format!("cannot read {path}: {error}"));
    let result = read(COVERAGE_SUMMARY).and_then(|summary| {
        let floors = read(coverage::FLOORS_FILE)?;
        let measured = coverage::per_crate(&summary).map_err(|error| error.to_string())?;
        coverage::shortfalls(&measured, &floors).map_err(|error| error.to_string())
    });
    match result {
        Ok(shortfalls) => failed_if_any(&shortfalls),
        Err(reason) => Outcome::Failed(reason),
    }
}

fn decision_log(root: &Path) -> Outcome {
    match decisions::repo::check(root) {
        Ok(findings) => failed_if_any(&findings),
        Err(error) => Outcome::Failed(format!("cannot read the decision log: {error}")),
    }
}

fn failed_if_any(problems: &[impl std::fmt::Display]) -> Outcome {
    if problems.is_empty() {
        return Outcome::Passed;
    }
    let mut reason = format!("{} found", problems.len());
    for problem in problems {
        reason.push_str("\n        ");
        reason.push_str(&problem.to_string());
    }
    Outcome::Failed(reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(program: &'static str, args: Vec<&'static str>) -> Step {
        Step::Command {
            name: "a step",
            program,
            args,
            env: vec![],
            install: Some("install it"),
        }
    }

    fn scratch(test: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("xtask-runner-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("target")).unwrap();
        root
    }

    #[test]
    fn passes_a_program_that_succeeds() {
        let mut runner = ProcessRunner::new(".");
        assert_eq!(runner.run(&command("cargo", vec!["--version"])), Outcome::Passed);
    }

    #[test]
    fn fails_a_program_that_fails_and_says_how_to_install_it() {
        let mut runner = ProcessRunner::new(".");
        let Outcome::Failed(reason) = runner.run(&command("cargo", vec!["no-such-subcommand-of-cargo"])) else {
            panic!("expected a failure");
        };
        assert!(reason.contains("install it"), "{reason}");
    }

    #[test]
    fn fails_a_program_that_cannot_start() {
        let mut runner = ProcessRunner::new(".");
        let Outcome::Failed(reason) = runner.run(&command("no-such-program-for-the-gate", vec![])) else {
            panic!("expected a failure");
        };
        assert!(reason.starts_with("cannot start"), "{reason}");
    }

    #[test]
    fn checks_the_coverage_summary_against_the_floors() {
        let root = scratch("coverage");
        let file = r#"{"filename":"/r/crates/a/src/lib.rs","summary":{"lines":{"count":4,"covered":3}}}"#;
        fs::write(
            root.join(COVERAGE_SUMMARY),
            format!(r#"{{"data":[{{"files":[{file}]}}]}}"#),
        )
        .unwrap();
        fs::write(root.join(coverage::FLOORS_FILE), "[floors]\na = 75.0\n").unwrap();
        assert_eq!(ProcessRunner::new(&root).run(&Step::CoverageFloors), Outcome::Passed);
        fs::write(root.join(coverage::FLOORS_FILE), "[floors]\na = 80.0\n").unwrap();
        assert!(matches!(
            ProcessRunner::new(&root).run(&Step::CoverageFloors),
            Outcome::Failed(_)
        ));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn fails_the_coverage_step_without_a_summary() {
        let root = scratch("no-summary");
        let Outcome::Failed(reason) = ProcessRunner::new(&root).run(&Step::CoverageFloors) else {
            panic!("expected a failure");
        };
        assert!(
            reason.starts_with("cannot read target/llvm-cov-summary.json"),
            "{reason}"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn checks_the_decision_log() {
        let root = scratch("decisions");
        fs::create_dir_all(root.join(decisions::repo::LOG_FOLDER)).unwrap();
        fs::write(root.join(decisions::repo::LOG_FOLDER).join("ranges.md"), "").unwrap();
        assert_eq!(ProcessRunner::new(&root).run(&Step::DecisionLog), Outcome::Passed);
        fs::write(root.join("notes.md"), "see D3333").unwrap();
        assert!(matches!(
            ProcessRunner::new(&root).run(&Step::DecisionLog),
            Outcome::Failed(_)
        ));
        fs::remove_dir_all(root.join(decisions::repo::LOG_FOLDER)).unwrap();
        assert!(matches!(
            ProcessRunner::new(&root).run(&Step::DecisionLog),
            Outcome::Failed(_)
        ));
        let _ = fs::remove_dir_all(root);
    }
}

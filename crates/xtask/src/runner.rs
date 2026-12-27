//! Runs the gate's steps for real: programs as child processes, the coverage and decision checks in this process.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::coverage;
use crate::decisions;
use crate::gate::{COVERAGE_SUMMARY, HINTS_ARGS, HINTS_CONFIG, Outcome, Runner, Step};
use crate::layering;
use crate::mappings;
use crate::npm_audit;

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
            Step::ReadabilityHints => readability_hints(&self.root),
            Step::CoverageFloors => coverage_floors(&self.root),
            Step::DecisionLog => decision_log(&self.root),
            Step::Layering => layering(&self.root),
            Step::Mappings => mappings(&self.root),
            Step::NpmAudit => npm_audit(&self.root),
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

fn readability_hints(root: &Path) -> Outcome {
    let output = Command::new("cargo")
        .args(HINTS_ARGS)
        .env("CLIPPY_CONF_DIR", root.join(HINTS_CONFIG))
        .current_dir(root)
        .output();
    match output {
        Ok(output) if output.status.success() => hints_in(&String::from_utf8_lossy(&output.stderr)),
        Ok(output) => Outcome::Failed(format!("cargo clippy ended with {}", output.status)),
        Err(error) => Outcome::Failed(format!("cannot start cargo: {error}")),
    }
}

/// The functions over the soft limit, from clippy's short messages.
fn hints_in(clippy_output: &str) -> Outcome {
    let hints: Vec<String> = clippy_output
        .lines()
        .filter_map(|line| line.split_once(": warning: "))
        .filter(|(_, message)| message.starts_with("this function has too many lines"))
        .map(|(place, message)| format!("{}: {message}", place.replace('\\', "/")))
        .collect();
    match hints.len() {
        0 => Outcome::Passed,
        1 => Outcome::Noted(format!("1 function over the soft limit\n        {}", hints[0])),
        count => Outcome::Noted(format!(
            "{count} functions over the soft limit\n        {}",
            hints.join("\n        ")
        )),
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

fn layering(root: &Path) -> Outcome {
    let output = Command::new("cargo")
        .args(layering::METADATA_ARGS)
        .current_dir(root)
        .output();
    match output {
        Ok(output) if output.status.success() => match layering::breaches(&String::from_utf8_lossy(&output.stdout)) {
            Ok(breaches) => failed_if_any(&breaches),
            Err(error) => Outcome::Failed(format!("cannot read cargo metadata: {error}")),
        },
        Ok(output) => Outcome::Failed(format!(
            "cargo metadata ended with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )),
        Err(error) => Outcome::Failed(format!("cannot start cargo: {error}")),
    }
}

fn mappings(root: &Path) -> Outcome {
    match mappings::breaches(root) {
        Ok(breaches) => failed_if_any(&breaches),
        Err(error) => Outcome::Failed(format!("cannot read the mapping crates: {error}")),
    }
}

/// npm is a script on Windows, which `Command` does not find by its bare name.
const NPM: &str = if cfg!(windows) { "npm.cmd" } else { "npm" };

fn npm_audit(root: &Path) -> Outcome {
    let checked = fs::read_to_string(root.join(npm_audit::ALLOW_FILE))
        .map_err(|error| format!("cannot read {}: {error}", npm_audit::ALLOW_FILE))
        .and_then(|text| npm_audit::policy(&text).map_err(|error| error.to_string()))
        .and_then(|policy| audit_folders(root, &policy));
    match checked {
        Ok(problems) => failed_if_any(&problems),
        Err(reason) => Outcome::Failed(reason),
    }
}

fn audit_folders(root: &Path, policy: &npm_audit::Policy) -> Result<Vec<npm_audit::Problem>, String> {
    let mut problems = Vec::new();
    for folder in &policy.folders {
        // npm audit ends with an error whenever it finds something; what it found is in its output either way.
        let output = Command::new(NPM)
            .args(["audit", "--json"])
            .current_dir(root.join(folder))
            .output()
            .map_err(|error| format!("cannot start npm in {folder}: {error}"))?;
        let found = npm_audit::advisories(&String::from_utf8_lossy(&output.stdout))
            .map_err(|error| format!("{folder}: {error}"))?;
        problems.extend(npm_audit::problems(folder, &found, policy));
    }
    Ok(problems)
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
    fn notes_each_function_over_the_soft_limit() {
        let output = "   Compiling a v0.0.0\n\
            crates/a/src/lib.rs:10:1: warning: this function has too many lines (72/60)\n\
            crates/a/src/lib.rs:12:5: warning: used `unwrap()` on a `Result` value\n\
            crates/b/src/lib.rs:3:1: warning: this function has too many lines (61/60)\n";
        assert_eq!(
            hints_in(output),
            Outcome::Noted(
                "2 functions over the soft limit\n        \
                 crates/a/src/lib.rs:10:1: this function has too many lines (72/60)\n        \
                 crates/b/src/lib.rs:3:1: this function has too many lines (61/60)"
                    .to_owned()
            )
        );
    }

    /// A crate of its own in a scratch folder, with the soft limits, and `body` as its library.
    fn scratch_crate(test: &str, body: &str) -> PathBuf {
        let root = scratch(test);
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"probe\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lints.clippy]\ntoo_many_lines = \"warn\"\n",
        )
        .unwrap();
        fs::write(
            root.join("Cargo.lock"),
            "version = 4\n\n[[package]]\nname = \"probe\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/lib.rs"), body).unwrap();
        fs::create_dir_all(root.join(HINTS_CONFIG)).unwrap();
        fs::write(
            root.join(HINTS_CONFIG).join("clippy.toml"),
            "too-many-lines-threshold = 60\n",
        )
        .unwrap();
        root
    }

    #[test]
    fn runs_clippy_against_the_soft_limit() {
        let long_function = format!(
            "//! Probe.\n\n/// Long.\npub fn long() -> u32 {{\n{}    0\n}}\n",
            "    let _ = 1;\n".repeat(70)
        );
        let root = scratch_crate("hints", &long_function);
        let outcome = ProcessRunner::new(&root).run(&Step::ReadabilityHints);
        let Outcome::Noted(hints) = outcome else {
            panic!("expected a hint, got {outcome:?}");
        };
        assert!(hints.starts_with("1 function over the soft limit"), "{hints}");
        assert!(
            hints.contains("src/lib.rs:4:1: this function has too many lines (71/60)"),
            "{hints}"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn fails_the_hints_when_clippy_cannot_check_the_code() {
        let root = scratch_crate("hints-broken", "pub fn broken( {}\n");
        assert!(matches!(
            ProcessRunner::new(&root).run(&Step::ReadabilityHints),
            Outcome::Failed(_)
        ));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn writes_the_places_of_hints_with_slashes_on_every_system() {
        let output = "crates\\a\\src\\lib.rs:10:1: warning: this function has too many lines (72/60)\n";
        assert_eq!(
            hints_in(output),
            Outcome::Noted(
                "1 function over the soft limit\n        crates/a/src/lib.rs:10:1: this function has too many lines (72/60)"
                    .to_owned()
            )
        );
    }

    #[test]
    fn passes_when_no_function_is_over_the_soft_limit() {
        assert_eq!(
            hints_in("crates/a/src/lib.rs:12:5: warning: used `unwrap()`\n"),
            Outcome::Passed
        );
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
    fn passes_the_npm_audit_of_no_folders_and_fails_without_its_file() {
        let root = scratch("npm-none");
        assert!(matches!(
            ProcessRunner::new(&root).run(&Step::NpmAudit),
            Outcome::Failed(_)
        ));
        fs::write(root.join(npm_audit::ALLOW_FILE), "folders = []\n").unwrap();
        assert_eq!(ProcessRunner::new(&root).run(&Step::NpmAudit), Outcome::Passed);
        fs::write(root.join(npm_audit::ALLOW_FILE), "folders = [").unwrap();
        assert!(matches!(
            ProcessRunner::new(&root).run(&Step::NpmAudit),
            Outcome::Failed(_)
        ));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn fails_the_npm_audit_of_a_folder_it_cannot_audit() {
        let root = scratch("npm-no-lock");
        fs::create_dir_all(root.join("web")).unwrap();
        fs::write(root.join(npm_audit::ALLOW_FILE), "folders = [\"web\"]\n").unwrap();
        let Outcome::Failed(reason) = ProcessRunner::new(&root).run(&Step::NpmAudit) else {
            panic!("a folder without a lock file cannot be audited");
        };
        assert!(
            reason.starts_with("web: ") || reason.starts_with("cannot start npm"),
            "{reason}"
        );
        let _ = fs::remove_dir_all(root);
    }

    /// Must not break: E18.10. The key risk of the layering check: it says that all is well without having looked.
    #[test]
    fn must_not_break_the_layering_of_a_real_workspace_is_checked() {
        let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        assert_eq!(ProcessRunner::new(checkout).run(&Step::Layering), Outcome::Passed);
        let root = scratch_crate("layering", "");
        assert_eq!(
            ProcessRunner::new(&root).run(&Step::Layering),
            Outcome::Failed(
                "1 found\n        probe has no layer: say in crates/xtask/src/layering.rs where it stands".to_owned()
            )
        );
        fs::write(root.join("Cargo.toml"), "[package").unwrap();
        let Outcome::Failed(reason) = ProcessRunner::new(&root).run(&Step::Layering) else {
            panic!("a workspace cargo cannot read was not checked");
        };
        assert!(reason.starts_with("cargo metadata ended with"), "{reason}");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn checks_the_mapping_crates_and_says_what_they_pass_over() {
        let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        assert_eq!(ProcessRunner::new(checkout).run(&Step::Mappings), Outcome::Passed);
        let root = scratch("mappings");
        let sources = root.join("crates/claudia-composes-office/src");
        fs::create_dir_all(&sources).unwrap();
        fs::write(sources.join("a.rs"), "fn f() { let _ = a; }").unwrap();
        let Outcome::Failed(reason) = ProcessRunner::new(&root).run(&Step::Mappings) else {
            panic!("a value was thrown away");
        };
        assert!(
            reason.contains("crates/claudia-composes-office/src/a.rs:1: "),
            "{reason}"
        );
        fs::write(sources.join("a.rs"), [0xff]).unwrap();
        let Outcome::Failed(reason) = ProcessRunner::new(&root).run(&Step::Mappings) else {
            panic!("a file that cannot be read was not checked");
        };
        assert!(reason.starts_with("cannot read the mapping crates"), "{reason}");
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

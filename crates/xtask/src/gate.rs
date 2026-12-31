//! The gate (coding standards §1): every check a patch must pass, run the same on a developer machine and in CI.

use std::fmt;

/// The folder of the clippy configuration with the soft limits, from the repository's root (D3002).
pub const HINTS_CONFIG: &str = "crates/xtask/hints";

/// The cargo arguments of the readability hints: clippy against the soft limits, in a target folder of its own, so
/// that its results never mix with those of the lints, which use the hard limits. Without colour, whatever
/// `CARGO_TERM_COLOR` says, so that the warnings can be read.
pub const HINTS_ARGS: [&str; 10] = [
    "clippy",
    "--workspace",
    "--all-targets",
    "--locked",
    "--target-dir",
    "target/hints",
    "--message-format",
    "short",
    "--color",
    "never",
];

/// The JSON summary that the test step writes and the coverage step reads, from the repository's root.
pub const COVERAGE_SUMMARY: &str = "target/llvm-cov-summary.json";

/// The files left out of the coverage report: the `PyO3` shims, which the `PyO3` loop tests and `cargo test` cannot
/// (D3016), and what is GTK's in the Linux desktop client, which CI's job `linux-client` tests in a Wayland session
/// (Taiga #1259). Either separator, for Windows.
pub const NOT_MEASURED: &str = r"crates[/\\](claudia-py[/\\]|claudia-linux[/\\]src[/\\](shell[/\\]|main\.rs|lib\.rs))";

/// One check of the gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// A program run from the repository's root.
    Command {
        /// What the step checks, as the report names it.
        name: &'static str,
        /// The program, looked up on the path.
        program: &'static str,
        /// Its arguments.
        args: Vec<&'static str>,
        /// Variables set for it.
        env: Vec<(&'static str, &'static str)>,
        /// How to install what it needs, said when it fails.
        install: Option<&'static str>,
    },
    /// Functions longer than the soft limit, for review; never fails (D3002).
    ReadabilityHints,
    /// The coverage of each crate against its floor, from the summary of the test step.
    CoverageFloors,
    /// The decision log (coding standards §8).
    DecisionLog,
    /// Which crate depends on which, against the layers (coding standards §3).
    Layering,
    /// What the mapping crates may not have, so that nothing is lost in silence (D3242).
    Mappings,
    /// `npm audit` of every npm folder, against the exceptions in `npm-audit.toml` (coding standards §7).
    NpmAudit,
}

impl Step {
    /// What the step checks, as the report names it.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Command { name, .. } => name,
            Self::ReadabilityHints => "readability hints",
            Self::CoverageFloors => "coverage floors",
            Self::DecisionLog => "decision log",
            Self::Layering => "layering",
            Self::Mappings => "mappings",
            Self::NpmAudit => "npm audit",
        }
    }

    /// The step whose result this one reads, so that it is not checked when that one failed.
    #[must_use]
    pub fn needs(&self) -> Option<&'static str> {
        match self {
            Self::CoverageFloors => Some("tests"),
            Self::Command { .. }
            | Self::ReadabilityHints
            | Self::DecisionLog
            | Self::Layering
            | Self::Mappings
            | Self::NpmAudit => None,
        }
    }
}

/// How a step ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The check passed.
    Passed,
    /// The check failed, for the reason given.
    Failed(String),
    /// The check found things worth a look in review; they do not fail the gate.
    Noted(String),
}

/// Runs one step; the gate decides which steps and in what order.
pub trait Runner {
    /// Runs `step` and says how it ended.
    fn run(&mut self, step: &Step) -> Outcome;
}

/// The outcome of every step, in the order they ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report(pub Vec<(&'static str, Outcome)>);

impl Report {
    /// Whether every step passed.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.0.iter().all(|(_, outcome)| !matches!(outcome, Outcome::Failed(_)))
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (name, outcome) in &self.0 {
            match outcome {
                Outcome::Passed => writeln!(f, "passed  {name}")?,
                Outcome::Failed(reason) => writeln!(f, "FAILED  {name}: {reason}")?,
                Outcome::Noted(hints) => writeln!(f, "noted   {name}: {hints}")?,
            }
        }
        Ok(())
    }
}

/// The steps of the gate, in the order they run.
#[must_use]
pub fn steps() -> Vec<Step> {
    vec![
        cargo("format", &["fmt", "--all", "--check"], None),
        cargo(
            "lints",
            &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--locked",
                "--",
                "-D",
                "warnings",
            ],
            None,
        ),
        Step::ReadabilityHints,
        cargo(
            "tests",
            &[
                "llvm-cov",
                "nextest",
                "--workspace",
                "--locked",
                "--json",
                "--summary-only",
                "--ignore-filename-regex",
                NOT_MEASURED,
                "--output-path",
                COVERAGE_SUMMARY,
            ],
            Some("cargo install --locked cargo-llvm-cov cargo-nextest"),
        ),
        cargo("doc tests", &["test", "--doc", "--workspace", "--locked"], None),
        Step::CoverageFloors,
        Step::Command {
            name: "docs",
            program: "cargo",
            args: vec!["doc", "--workspace", "--no-deps", "--locked"],
            env: vec![("RUSTDOCFLAGS", "-D warnings")],
            install: None,
        },
        cargo(
            "dependencies",
            &["deny", "--locked", "check"],
            Some("cargo install --locked cargo-deny"),
        ),
        Step::DecisionLog,
        Step::Layering,
        Step::Mappings,
    ]
}

fn cargo(name: &'static str, args: &[&'static str], install: Option<&'static str>) -> Step {
    Step::Command {
        name,
        program: "cargo",
        args: args.to_vec(),
        env: vec![],
        install,
    }
}

/// Runs every step, also after one has failed, so one run shows everything that is wrong.
pub fn run(steps: &[Step], runner: &mut impl Runner) -> Report {
    let mut outcomes: Vec<(&'static str, Outcome)> = Vec::new();
    for step in steps {
        let failed_before = step.needs().filter(|needed| failed(&outcomes, needed));
        let outcome = match failed_before {
            Some(needed) => Outcome::Failed(format!("not checked, because {needed} failed")),
            None => runner.run(step),
        };
        outcomes.push((step.name(), outcome));
    }
    Report(outcomes)
}

fn failed(outcomes: &[(&'static str, Outcome)], name: &str) -> bool {
    outcomes
        .iter()
        .any(|(step, outcome)| *step == name && *outcome != Outcome::Passed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Records the steps it is given and fails the ones named in `failing`.
    struct FakeRunner {
        failing: Vec<&'static str>,
        ran: Vec<&'static str>,
    }

    impl Runner for FakeRunner {
        fn run(&mut self, step: &Step) -> Outcome {
            self.ran.push(step.name());
            if self.failing.contains(&step.name()) {
                Outcome::Failed("broken".to_owned())
            } else {
                Outcome::Passed
            }
        }
    }

    fn command(name: &str) -> Step {
        steps().into_iter().find(|step| step.name() == name).unwrap()
    }

    /// Must not break: E18.0. The key risk of the gate: a check is dropped or softened, and a broken patch passes.
    #[test]
    fn must_not_break_the_gate_runs_every_check_of_the_standards() {
        let names: Vec<_> = steps().iter().map(Step::name).collect();
        assert_eq!(
            names,
            vec![
                "format",
                "lints",
                "readability hints",
                "tests",
                "doc tests",
                "coverage floors",
                "docs",
                "dependencies",
                "decision log",
                "layering",
                "mappings"
            ]
        );
        let Step::Command { args, .. } = command("lints") else {
            panic!("lints is a command")
        };
        assert!(
            args.ends_with(&["--", "-D", "warnings"]),
            "clippy warnings must fail the gate"
        );
        let Step::Command { env, .. } = command("docs") else {
            panic!("docs is a command")
        };
        assert!(
            env.contains(&("RUSTDOCFLAGS", "-D warnings")),
            "doc warnings must fail the gate"
        );
        let Step::Command { args, .. } = command("format") else {
            panic!("format is a command")
        };
        assert!(args.contains(&"--check"), "the gate must not reformat, only check");
    }

    #[test]
    fn notes_readability_hints_without_failing_the_gate() {
        let report = Report(vec![
            ("format", Outcome::Passed),
            (
                "readability hints",
                Outcome::Noted("1 function over 60 lines".to_owned()),
            ),
        ]);
        assert!(report.passed());
        assert_eq!(
            report.to_string(),
            "passed  format\nnoted   readability hints: 1 function over 60 lines\n"
        );
    }

    #[test]
    fn the_readability_hints_never_mix_with_the_lints() {
        assert!(
            HINTS_ARGS
                .windows(2)
                .any(|pair| pair == ["--target-dir", "target/hints"])
        );
        assert!(!HINTS_ARGS.contains(&"-D"), "hints must not fail the gate");
        assert!(HINTS_ARGS.contains(&"--locked"));
        assert!(
            HINTS_ARGS.windows(2).any(|pair| pair == ["--color", "never"]),
            "colour codes would hide the warnings from the parser"
        );
        assert!(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(HINTS_CONFIG)
                .join("clippy.toml")
                .is_file()
        );
    }

    #[test]
    fn the_tests_write_the_summary_the_coverage_step_reads() {
        let Step::Command { args, .. } = command("tests") else {
            panic!("tests is a command")
        };
        assert!(args.windows(2).any(|pair| pair == ["--output-path", COVERAGE_SUMMARY]));
    }

    #[test]
    fn the_coverage_leaves_out_the_pyo3_shims() {
        let Step::Command { args, .. } = command("tests") else {
            panic!("tests is a command")
        };
        assert!(
            args.windows(2)
                .any(|pair| pair == ["--ignore-filename-regex", NOT_MEASURED])
        );
    }

    #[test]
    fn every_command_runs_with_the_locked_dependencies() {
        for step in steps() {
            if let Step::Command { name, args, .. } = step {
                assert!(
                    args.contains(&"--locked") || name == "format",
                    "{name} must use Cargo.lock as it is"
                );
            }
        }
    }

    #[test]
    fn passes_when_every_step_passes() {
        let mut runner = FakeRunner {
            failing: vec![],
            ran: vec![],
        };
        assert!(run(&steps(), &mut runner).passed());
    }

    #[test]
    fn runs_every_step_after_one_fails_and_fails_as_a_whole() {
        let mut runner = FakeRunner {
            failing: vec!["lints"],
            ran: vec![],
        };
        let report = run(&steps(), &mut runner);
        assert!(!report.passed());
        assert_eq!(runner.ran.len(), steps().len());
        assert_eq!(report.0[1], ("lints", Outcome::Failed("broken".to_owned())));
    }

    #[test]
    fn fails_the_coverage_floors_without_reading_a_summary_when_the_tests_failed() {
        let mut runner = FakeRunner {
            failing: vec!["tests"],
            ran: vec![],
        };
        let report = run(&steps(), &mut runner);
        assert!(
            !runner.ran.contains(&"coverage floors"),
            "a summary left from an earlier run must not be read"
        );
        let (_, coverage) = report.0.iter().find(|(name, _)| *name == "coverage floors").unwrap();
        assert_eq!(
            *coverage,
            Outcome::Failed("not checked, because tests failed".to_owned())
        );
    }

    #[test]
    fn reports_each_step_on_a_line_of_its_own() {
        let report = Report(vec![
            ("format", Outcome::Passed),
            ("lints", Outcome::Failed("2 warnings".to_owned())),
        ]);
        assert_eq!(report.to_string(), "passed  format\nFAILED  lints: 2 warnings\n");
    }
}

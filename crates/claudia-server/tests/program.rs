//! Starting the program: its run id, the author's name and the other devices' addresses.

mod common;

use clap::Parser;
use claudia_server::program::{CommandLine, Program};
use common::Scratch;

/// The program started on the data folder `scratch`, with `more` on its command line.
#[expect(clippy::panic, reason = "a helper of the tests, where a panic is the failure wanted")]
fn start(scratch: &Scratch, more: &[&str]) -> Program {
    let data = scratch.path().to_str().unwrap_or_default().to_owned();
    let mut arguments = vec!["claudia".to_owned(), "--data".to_owned(), data];
    arguments.extend(more.iter().map(|&argument| argument.to_owned()));
    Program::start(CommandLine::parse_from(arguments)).unwrap_or_else(|error| panic!("{error}"))
}

/// Every file under `folder`, read as bytes.
fn every_file(folder: &std::path::Path) -> Vec<Vec<u8>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(every_file(&path));
        } else {
            files.extend(std::fs::read(&path));
        }
    }
    files
}

#[test]
fn each_run_draws_its_own_run_id_and_keeps_it_nowhere() {
    let scratch = Scratch::new("program-run");
    let first = start(&scratch, &[]);
    let run = first.run_id();
    drop(first);
    let second = start(&scratch, &[]);
    assert_ne!(second.run_id(), run);
    assert_ne!(second.run_id().to_bytes(), run.to_bytes());
    let bytes = run.to_bytes();
    let hex = format!("{:016x}", u64::from_be_bytes(bytes));
    for file in every_file(scratch.path()) {
        assert!(!file.windows(8).any(|window| window == bytes));
        assert!(!file.windows(16).any(|window| window == hex.as_bytes()));
    }
}

#[test]
fn the_author_name_of_the_command_line_wins_over_the_settings() {
    let scratch = Scratch::new("program-name");
    std::fs::create_dir_all(scratch.path()).unwrap();
    std::fs::write(
        scratch.path().join("settings.toml"),
        "format = 1\nauthor_name = \"Ann\"\n",
    )
    .unwrap();
    assert_eq!(start(&scratch, &[]).author_name(), "Ann");
    assert_eq!(start(&scratch, &["--author-name", "Ben"]).author_name(), "Ben");
}

#[test]
fn the_other_devices_are_kept_for_the_connections() {
    let scratch = Scratch::new("program-devices");
    let program = start(&scratch, &["--device", "192.0.2.7:8765"]);
    assert_eq!(program.devices(), ["192.0.2.7:8765"]);
    assert_eq!(program.data().settings().radius(), 5);
}

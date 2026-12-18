//! Starting the program: the author's name and the other devices' addresses.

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

#[tokio::test]
async fn the_program_opens_its_documents_in_its_data_folder() {
    let scratch = Scratch::new("program-documents");
    let program = start(&scratch, &[]);
    let window = program.documents().attach_window("letter").await;
    assert!(window.is_ok());
    assert!(
        scratch
            .path()
            .join("documents")
            .join("letter")
            .join("document.jsonl")
            .exists()
    );
}

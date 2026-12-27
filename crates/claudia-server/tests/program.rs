//! Starting the program: the author's name and the other devices' addresses.

mod common;
mod empty_document;
#[path = "devices/scripted.rs"]
mod scripted;
mod signed_in;

use clap::Parser;
use claudia_core::replication::{Dot, OpeningId};
use claudia_server::connection::wire::ConnectionEnd;
use claudia_server::program::{CommandLine, DataFolder, DocumentId, Program};
use common::Scratch;
use scripted::Scripted;

/// The document "letter": named by the creating step another device makes in these tests, its opening 77 (D3110).
const LETTER: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x4d),
    counter: 1,
});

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
async fn the_program_opens_its_documents_in_its_working_folder() {
    let scratch = Scratch::new("program-documents");
    empty_document::make(scratch.path(), LETTER);
    let program = start(&scratch, &[]);
    let window = signed_in::window(program.documents(), LETTER).await;
    assert!(window.is_ok());
}

#[tokio::test]
async fn the_program_opens_every_document_at_its_start_and_closes_each_cleanly_at_its_stop() {
    let scratch = Scratch::new("program-start-stop");
    let letter = scratch.path().join("documents").join(LETTER.to_string());
    empty_document::make(scratch.path(), LETTER);
    let program = start(&scratch, &[]);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    program.serve(listener, std::future::ready(())).await.unwrap();
    // Opened: its folder got its replica id and an opening; closed cleanly: no opening is left on its list.
    assert!(letter.join("replica.toml").exists());
    assert!(letter.join("openings.toml").exists());
    let data = DataFolder::lock(scratch.path()).unwrap();
    assert_eq!(data.open_document(LETTER).unwrap().not_closed_cleanly(), []);
}

#[tokio::test]
async fn a_folder_of_documents_that_cannot_be_read_is_said_when_the_program_serves() {
    let scratch = Scratch::new("program-unreadable");
    std::fs::create_dir_all(scratch.path()).unwrap();
    // A file where the folder of the documents goes.
    std::fs::write(scratch.path().join("documents"), "").unwrap();
    let program = start(&scratch, &[]);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let refused = program.serve(listener, std::future::ready(())).await;
    assert!(matches!(refused, Err(claudia_server::Error::Io { .. })), "{refused:?}");
}

#[tokio::test]
async fn a_program_dials_the_devices_its_command_line_names_for_every_document() {
    let scratch = Scratch::new("program-dials");
    empty_document::make(scratch.path(), LETTER);
    let other = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = other.local_addr().unwrap().to_string();
    let program = start(&scratch, &["--device", &address]);
    let web = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let devices = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let serving = tokio::spawn(program.serve_with_devices(web, devices, async {
        let _ = stopped.await;
    }));
    let (stream, _) = other.accept().await.unwrap();
    let mut other = Scripted::meet(stream, ConnectionEnd::Listener).await;
    assert!(other.hears_hello_for(LETTER).await);
    stop.send(()).unwrap();
    serving.await.unwrap().unwrap();
}

#[tokio::test]
async fn a_program_answers_a_device_that_connects_to_it() {
    let scratch = Scratch::new("program-answers");
    empty_document::make(scratch.path(), LETTER);
    let program = start(&scratch, &[]);
    let web = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let devices = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = devices.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let serving = tokio::spawn(program.serve_with_devices(web, devices, async {
        let _ = stopped.await;
    }));
    let mut other = Scripted::dial(address, LETTER).await;
    assert!(other.hears_hello_for(LETTER).await);
    let people = other.people_have().await;
    assert_eq!((people.records.len(), people.key_slots.len()), (2, 8));
    stop.send(()).unwrap();
    serving.await.unwrap().unwrap();
}

#[test]
fn the_address_for_other_devices_is_the_command_lines() {
    let scratch = Scratch::new("program-listen");
    let program = start(&scratch, &["--listen", "127.0.0.1:9007"]);
    assert_eq!(program.listen(), "127.0.0.1:9007".parse().unwrap());
}

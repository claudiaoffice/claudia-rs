//! Starting the program: the author's name, the places it knows, and where other devices reach it.

mod common;
mod empty_document;
#[path = "devices/scripted.rs"]
mod scripted;

use clap::Parser;
use claudia_core::replication::{Dot, OpeningId};
use claudia_server::connection::wire::{ConnectionEnd, Message};
use claudia_server::host::PeopleHave;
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

#[tokio::test]
async fn the_program_opens_its_documents_in_its_working_folder() {
    let scratch = Scratch::new("program-documents");
    empty_document::make(scratch.path(), LETTER);
    let program = start(&scratch, &[]);
    let window = program.documents().attach_window(LETTER).await;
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
    // Opened: its folder got its author and an opening; closed cleanly: no opening is left on its list.
    assert!(letter.join("author.toml").exists());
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
async fn a_program_dials_the_places_it_knows() {
    let scratch = Scratch::new("program-dials");
    std::fs::create_dir_all(scratch.path()).unwrap();
    let other = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = other.local_addr().unwrap();
    let device = "05".repeat(32);
    let place = format!("[[places]]\ndevice = \"{device}\"\nname = \"Ben's laptop\"\naddress = \"{address}\"\n");
    std::fs::write(scratch.path().join("places.toml"), format!("format = 1\n{place}")).unwrap();
    let program = start(&scratch, &[]);
    let web = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let serving = tokio::spawn(program.serve_with_devices(web, None, async {
        let _ = stopped.await;
    }));
    let (stream, _) = other.accept().await.unwrap();
    let mut other = Scripted::meet(stream, ConnectionEnd::Listener).await;
    let Message::DeviceHello(hello) = other.message().await else {
        panic!("a device hello first");
    };
    assert_eq!(hello.port, 0, "nobody reaches a program that does not listen");
    stop.send(()).unwrap();
    serving.await.unwrap().unwrap();
}

#[tokio::test]
async fn a_program_answers_a_device_that_connects_to_it() {
    let scratch = Scratch::new("program-answers");
    empty_document::make(scratch.path(), LETTER);
    let program = start(&scratch, &[]);
    let _accepting = scripted::accepting_everything(program.places());
    let web = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let devices = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = devices.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let serving = tokio::spawn(program.serve_with_devices(web, Some(devices), async {
        let _ = stopped.await;
    }));
    let mut other = Scripted::dial(address, LETTER).await;
    assert!(other.hears_hello_for(LETTER).await);
    assert_eq!(other.people_have().await, PeopleHave::default());
    stop.send(()).unwrap();
    serving.await.unwrap().unwrap();
}

/// The command line says where, else the settings file whether (D3212).
#[test]
fn others_reach_the_program_unless_the_settings_turn_it_off() {
    let scratch = Scratch::new("program-listen");
    let listen = |more: &[&str]| start(&scratch, more).listen();
    let own = "127.0.0.1:9007".parse().ok();
    assert_eq!(listen(&[]), "0.0.0.0:8766".parse().ok());
    assert_eq!(listen(&["--listen", "127.0.0.1:9007"]), own);
    std::fs::write(scratch.path().join("settings.toml"), "format = 1\nlisten = false\n").unwrap();
    assert_eq!(listen(&[]), None);
    assert_eq!(listen(&["--listen", "127.0.0.1:9007"]), own);
}

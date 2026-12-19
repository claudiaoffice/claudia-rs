//! One end of a connection against a scripted other end, on a stream in memory: the hellos, catch-up one part per
//! have, caught up, live steps, and the closing reasons (D3161–D3163).

use std::path::PathBuf;

use claudia_core::replication::{
    AllowAll, AuthorId, Dot, Key, OpeningId, Primitive, Primitives, Replica, VersionVector,
};
use claudia_core::storage::Store;
use claudia_document_file::JsonLinesStore;
use tokio::io::{AsyncWriteExt, DuplexStream, ReadHalf, WriteHalf, duplex, split};

use super::*;
use crate::connection::wire::Kind;
use crate::program::DataFolder;

/// The document of the tests, named by the dot of its creating step, which `steps_of_a_peer` makes.
const LETTER: &str = "000000000000004d-1";

/// The dot of the creating step of [`LETTER`].
fn letter() -> Dot {
    Dot {
        opening: OpeningId::from_random(0x4d),
        counter: 1,
    }
}

/// Another document, which no device of the tests has.
fn memo() -> Dot {
    Dot {
        opening: OpeningId::from_random(0x4e),
        counter: 1,
    }
}

/// A data folder of its own for one test, deleted when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir()
            .join("claudia-server-tests")
            .join(format!("{}-exchange-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    /// The documents of the folder, after the document [`LETTER`] was given `steps`.
    fn documents(&self, steps: &[SealedStep]) -> Documents {
        let folder = self.0.join("documents").join(LETTER);
        let mut store = JsonLinesStore::open(folder.join("document.jsonl"), folder.join("session")).unwrap();
        for step in steps {
            store.append(step.clone()).unwrap();
        }
        drop(store);
        Documents::new(DataFolder::lock(&self.0).unwrap())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Steps another device made, sealed: the creating step, then `more` steps after it.
fn steps_of_a_peer(more: usize) -> Vec<SealedStep> {
    let mut peer = Replica::new(OpeningId::from_random(77));
    let author = AuthorId(7);
    let typing = || {
        Primitives(vec![Primitive::Insert {
            sequence: Key::of_document("text"),
            after: None,
            text: "a".into(),
        }])
    };
    let mut steps = vec![
        peer.create(author, 0, Primitives::default(), &AllowAll)
            .unwrap()
            .clone(),
    ];
    for _ in 0..more {
        steps.push(peer.make(author, 0, typing(), &AllowAll).unwrap().clone());
    }
    steps.iter().map(SealedStep::seal).collect()
}

/// What has exactly `steps`.
fn have_of(steps: &[SealedStep]) -> Have {
    let mut replica = Replica::new(OpeningId::from_random(1));
    for step in steps {
        replica.receive(step.unseal().unwrap(), &AllowAll).unwrap();
    }
    Have {
        steps: replica.history().version_vector().clone(),
        locks: VersionVector::default(),
    }
}

fn ids(steps: &[SealedStep]) -> Vec<Dot> {
    steps.iter().map(|step| step.id).collect()
}

/// The other end, scripted by the test: it writes frames and reads what comes.
struct Scripted {
    incoming: Incoming<ReadHalf<DuplexStream>>,
    writer: WriteHalf<DuplexStream>,
}

impl Scripted {
    async fn write(&mut self, message: &Message) {
        self.writer.write_all(&encode(message)).await.unwrap();
    }

    async fn read(&mut self) -> Received {
        self.incoming.next().await.unwrap()
    }

    /// Reads the next message other than a ping.
    async fn message(&mut self) -> Message {
        loop {
            match self.read().await {
                Received::Message(Message::Ping) => {}
                Received::Message(message) => return message,
                other => panic!("not a message: {other:?}"),
            }
        }
    }

    /// Sends the preamble and a hello for [`LETTER`] with `formats`, and reads the other end's.
    async fn hellos(&mut self, formats: Vec<u8>) -> Hello {
        self.writer.write_all(&PREAMBLE).await.unwrap();
        self.write(&Message::Hello(Hello {
            document: letter(),
            program_run: [9; 8],
            step_formats: formats,
        }))
        .await;
        self.incoming.preamble().await.unwrap();
        let Message::Hello(hello) = self.message().await else {
            panic!("a hello first");
        };
        hello
    }

    /// The hellos, then the other end's first have.
    async fn met(&mut self) -> Have {
        self.hellos(vec![1]).await;
        let Message::Have(have) = self.message().await else {
            panic!("a have after the hello");
        };
        have
    }
}

/// A connection whose listening end runs against `documents`, its other end scripted; its end comes on the handle.
fn listening(documents: Documents) -> (Scripted, tokio::task::JoinHandle<Ended>) {
    listening_on(std::sync::Arc::new(documents))
}

/// As [`listening`], on documents the test keeps too.
fn listening_on(documents: std::sync::Arc<Documents>) -> (Scripted, tokio::task::JoinHandle<Ended>) {
    let (ours, theirs) = duplex(1 << 20);
    let (reader, writer) = split(ours);
    let ended = tokio::spawn(async move { run(reader, writer, &documents, Side::Listener).await });
    let (reader, writer) = split(theirs);
    let scripted = Scripted {
        incoming: Incoming::new(reader),
        writer,
    };
    (scripted, ended)
}

/// A connection whose dialling end runs against `documents`, for [`LETTER`], its other end scripted as the listener.
fn dialling(documents: Documents) -> (Scripted, tokio::task::JoinHandle<Ended>) {
    let (ours, theirs) = duplex(1 << 20);
    let (reader, writer) = split(ours);
    let ended =
        tokio::spawn(async move { run(reader, writer, &documents, Side::Dialler { document: letter() }).await });
    let (reader, writer) = split(theirs);
    let scripted = Scripted {
        incoming: Incoming::new(reader),
        writer,
    };
    (scripted, ended)
}

impl Scripted {
    /// As the listener: reads the dialler's preamble and hello, and sends its preamble.
    async fn listen(&mut self) -> Hello {
        self.writer.write_all(&PREAMBLE).await.unwrap();
        self.incoming.preamble().await.unwrap();
        let Message::Hello(hello) = self.message().await else {
            panic!("a hello first");
        };
        hello
    }
}

fn hello_for(document: Dot) -> Message {
    Message::Hello(Hello {
        document,
        program_run: [9; 8],
        step_formats: vec![1],
    })
}

/// The listener's writer pings while it waits for the dialler's hello, which may take more than a second (D3165).
#[tokio::test]
async fn the_dialler_passes_over_pings_before_the_listeners_hello() {
    let scratch = Scratch::new("pings-first");
    let (mut other, _ended) = dialling(scratch.documents(&[]));
    assert_eq!(other.listen().await.document, letter());
    other.write(&Message::Ping).await;
    other.write(&Message::Ping).await;
    other.write(&hello_for(letter())).await;
    assert!(matches!(other.message().await, Message::Have(_)));
}

#[tokio::test]
async fn a_listener_that_closes_before_its_hello_ends_the_dialler_with_its_reason() {
    let scratch = Scratch::new("closed-first");
    let (mut other, ended) = dialling(scratch.documents(&[]));
    other.listen().await;
    other.write(&Message::Closing(ClosingReason::NotHere)).await;
    assert_eq!(ended.await.unwrap(), Ended::ClosedByOther(ClosingReason::NotHere));
}

#[tokio::test]
async fn a_hello_for_another_document_or_another_first_frame_is_malformed() {
    let scratch = Scratch::new("other-document");
    for first in [hello_for(memo()), Message::Have(Have::default())] {
        let (mut other, ended) = dialling(scratch.documents(&[]));
        other.listen().await;
        other.write(&first).await;
        assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Malformed));
    }
}

/// An end that is no device cannot make the other keep a long frame before it said what it is (D3165).
#[tokio::test]
async fn a_frame_before_the_hello_longer_than_a_hellos_limit_is_closed_limit() {
    let scratch = Scratch::new("long-hello");
    let (mut other, ended) = listening(scratch.documents(&[]));
    other.writer.write_all(&PREAMBLE).await.unwrap();
    let longer = u32::try_from(crate::connection::wire::HELLO_FRAME_LIMIT + 1).unwrap();
    other.writer.write_all(&longer.to_be_bytes()).await.unwrap();
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Limit));
}

#[tokio::test]
async fn a_listener_whose_program_stops_closes_stopping() {
    let scratch = Scratch::new("stopping");
    let documents = scratch.documents(&[]);
    documents.stop().await;
    let (mut other, ended) = listening(documents);
    other.writer.write_all(&PREAMBLE).await.unwrap();
    other.write(&hello_for(letter())).await;
    other.incoming.preamble().await.unwrap();
    assert_eq!(other.message().await, Message::Closing(ClosingReason::Stopping));
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Stopping));
}

#[tokio::test]
async fn a_connections_way_to_its_document_host_says_when_the_document_host_has_ended() {
    let scratch = Scratch::new("host-ended");
    let documents = scratch.documents(&[]);
    let host = documents.connect(LETTER).unwrap();
    assert!(!host.is_closed());
    documents.stop().await;
    assert!(host.is_closed());
}

#[tokio::test]
async fn a_connection_whose_program_stops_closes_stopping() {
    let scratch = Scratch::new("stops-later");
    let documents = std::sync::Arc::new(scratch.documents(&[]));
    let (mut other, ended) = listening_on(std::sync::Arc::clone(&documents));
    other.met().await;
    other.write(&Message::Have(Have::default())).await;
    assert_eq!(other.message().await, Message::CaughtUp);
    documents.stop().await;
    assert_eq!(other.message().await, Message::Closing(ClosingReason::Stopping));
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Stopping));
}

#[tokio::test]
async fn a_step_with_more_parents_than_the_limit_closes_the_connection_limit() {
    let scratch = Scratch::new("parents");
    let (mut other, ended) = listening(scratch.documents(&[]));
    other.met().await;
    let mut step = steps_of_a_peer(1)[1].unseal().unwrap();
    step.parents = vec![step.parents[0]; 1025];
    other.write(&Message::Steps(vec![SealedStep::seal(&step)])).await;
    assert_eq!(other.message().await, Message::Closing(ClosingReason::Limit));
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Limit));
}

#[tokio::test]
async fn the_listener_answers_a_hello_for_a_document_here_with_its_own_and_its_have() {
    let scratch = Scratch::new("hello");
    let steps = steps_of_a_peer(1);
    let documents = scratch.documents(&steps);
    let run_id = documents.program_run_id(LETTER).unwrap();
    let (mut other, _ended) = listening(documents);
    let hello = other.hellos(vec![1]).await;
    assert_eq!(
        hello,
        Hello {
            document: letter(),
            program_run: run_id.to_bytes(),
            step_formats: vec![STEP_FORMAT],
        }
    );
    assert_eq!(other.message().await, Message::Have(have_of(&steps)));
}

/// Must not break: E18.9. The key risk of catching up: a device that rejoins gets exactly the steps it lacks, in the
/// order stored, each after its parents, and then caught up (D3162).
#[tokio::test]
async fn must_not_break_catch_up_sends_exactly_what_the_other_lacks_and_then_caught_up() {
    let scratch = Scratch::new("exactly");
    let steps = steps_of_a_peer(5);
    let (mut other, _ended) = listening(scratch.documents(&steps));
    other.met().await;
    other.write(&Message::Have(have_of(&steps[..2]))).await;
    assert_eq!(other.message().await, Message::Steps(steps[2..].to_vec()));
    assert_eq!(other.message().await, Message::CaughtUp);
}

#[tokio::test]
async fn catch_up_goes_one_part_per_have() {
    let scratch = Scratch::new("parts");
    let steps = steps_of_a_peer(PART_STEPS + 9);
    let (mut other, _ended) = listening(scratch.documents(&steps));
    other.met().await;
    other.write(&Message::Have(Have::default())).await;
    let Message::Steps(first) = other.message().await else {
        panic!("a first part");
    };
    assert_eq!(ids(&first), ids(&steps[..PART_STEPS]));
    // Nothing more until the next have: steps that come are answered with a have, which would come after a second
    // part sent without waiting for one.
    other.write(&Message::Steps(Vec::new())).await;
    assert!(matches!(other.message().await, Message::Have(_)));
    other.write(&Message::Have(have_of(&first))).await;
    assert_eq!(other.message().await, Message::Steps(steps[PART_STEPS..].to_vec()));
    assert_eq!(other.message().await, Message::CaughtUp);
}

#[tokio::test]
async fn steps_that_come_are_taken_in_and_answered_with_a_have_until_the_other_said_caught_up() {
    let scratch = Scratch::new("taken");
    let steps = steps_of_a_peer(2);
    let (mut other, _ended) = listening(scratch.documents(&[]));
    other.met().await;
    other.write(&Message::Steps(steps[..2].to_vec())).await;
    assert_eq!(other.message().await, Message::Have(have_of(&steps[..2])));
    other.write(&Message::CaughtUp).await;
    other.write(&Message::Steps(steps[2..].to_vec())).await;
    // No have after the other said caught up: the next message is what the other's have asks for.
    other.write(&Message::Have(have_of(&steps))).await;
    assert_eq!(other.message().await, Message::CaughtUp);
}

#[tokio::test]
async fn after_caught_up_a_step_delivered_goes_out_live_and_a_have_asks_anew_for_all_at_once() {
    let scratch = Scratch::new("live");
    let steps = steps_of_a_peer(PART_STEPS + 3);
    let documents = scratch.documents(&steps[..1]);
    let typing = documents.connect(LETTER).unwrap();
    let (mut other, _ended) = listening(documents);
    other.met().await;
    other.write(&Message::Have(have_of(&steps[..1]))).await;
    assert_eq!(other.message().await, Message::CaughtUp);
    assert!(typing.receive(steps[1].clone()).await);
    assert_eq!(other.message().await, Message::Steps(vec![steps[1].clone()]));
    for step in &steps[2..] {
        typing.receive(step.clone()).await;
    }
    let mut live = Vec::new();
    while live.len() < steps.len() - 2 {
        let Message::Steps(frame) = other.message().await else {
            panic!("steps");
        };
        live.extend(frame);
    }
    other.write(&Message::Have(have_of(&steps[..1]))).await;
    let mut asked_anew = Vec::new();
    while asked_anew.len() < steps.len() - 1 {
        let Message::Steps(frame) = other.message().await else {
            panic!("every part, with no have between");
        };
        asked_anew.extend(frame);
    }
    assert_eq!(ids(&asked_anew), ids(&steps[1..]));
}

/// A peer that names documents not here, as made-up ones, makes the listener keep nothing for them: neither a document
/// host nor a program run id (D3161).
#[tokio::test]
async fn a_hello_for_a_document_not_here_is_closed_not_here_and_leaves_nothing_kept() {
    let scratch = Scratch::new("not-here");
    let documents = std::sync::Arc::new(scratch.documents(&[]));
    let (mut other, ended) = listening_on(std::sync::Arc::clone(&documents));
    other.writer.write_all(&PREAMBLE).await.unwrap();
    other
        .write(&Message::Hello(Hello {
            document: memo(),
            program_run: [9; 8],
            step_formats: vec![1],
        }))
        .await;
    other.incoming.preamble().await.unwrap();
    assert_eq!(other.message().await, Message::Closing(ClosingReason::NotHere));
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::NotHere));
    assert_eq!(documents.known(), 0);
}

#[tokio::test]
async fn an_end_that_reads_none_of_the_step_formats_here_is_closed_step_format() {
    let scratch = Scratch::new("format");
    let (mut other, ended) = listening(scratch.documents(&[]));
    other.hellos(vec![2]).await;
    assert_eq!(other.message().await, Message::Closing(ClosingReason::StepFormat));
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::StepFormat));
}

#[tokio::test]
async fn an_end_that_reached_itself_closes_self() {
    let scratch = Scratch::new("self");
    let documents = scratch.documents(&[]);
    let (ours, theirs) = duplex(1 << 16);
    let ((reader, writer), (their_reader, their_writer)) = (split(ours), split(theirs));
    let (dialled, listened) = tokio::join!(
        run(reader, writer, &documents, Side::Dialler { document: letter() }),
        run(their_reader, their_writer, &documents, Side::Listener),
    );
    assert_eq!(dialled, Ended::Closed(ClosingReason::ReachedItself));
    assert_eq!(listened, Ended::Closed(ClosingReason::ReachedItself));
}

#[tokio::test]
async fn bytes_that_are_no_step_close_the_connection_malformed() {
    let scratch = Scratch::new("malformed");
    let (mut other, ended) = listening(scratch.documents(&[]));
    other.met().await;
    let mut damaged = steps_of_a_peer(0).remove(0);
    damaged.bytes.push(0);
    other.write(&Message::Steps(vec![damaged])).await;
    assert_eq!(other.message().await, Message::Closing(ClosingReason::Malformed));
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Malformed));
}

#[tokio::test]
async fn a_second_hello_is_malformed_and_a_closing_ends_the_connection() {
    let scratch = Scratch::new("second-hello");
    let (mut other, ended) = listening(scratch.documents(&[]));
    let hello = other.hellos(vec![1]).await;
    other.write(&Message::Hello(hello)).await;
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Malformed));
    let (mut other, ended) = listening(scratch.documents(&[]));
    other.met().await;
    other.write(&Message::Closing(ClosingReason::Stopping)).await;
    assert_eq!(ended.await.unwrap(), Ended::ClosedByOther(ClosingReason::Stopping));
}

/// Locks and acknowledgements are Taiga #1060's, presence and previews #1061's: this build passes their frames over
/// and the connection goes on, as with a kind it does not know.
#[tokio::test]
async fn the_kinds_not_built_yet_and_unknown_kinds_are_passed_over_and_the_connection_goes_on() {
    let scratch = Scratch::new("not-built");
    let steps = steps_of_a_peer(1);
    let (mut other, _ended) = listening(scratch.documents(&steps));
    other.met().await;
    for kind in [Kind::Locks, Kind::Acknowledgement, Kind::Presence, Kind::Preview] {
        other.writer.write_all(&[0, 0, 0, 2, kind as u8, 0]).await.unwrap();
    }
    other.writer.write_all(&[0, 0, 0, 1, 99]).await.unwrap();
    other.write(&Message::Ping).await;
    other.write(&Message::Have(Have::default())).await;
    assert_eq!(other.message().await, Message::Steps(steps));
}

#[tokio::test(start_paused = true)]
async fn an_end_whose_hello_does_not_come_within_5_seconds_is_closed_limit() {
    let scratch = Scratch::new("slow-hello");
    let (mut other, ended) = listening(scratch.documents(&[]));
    other.writer.write_all(&PREAMBLE).await.unwrap();
    let hello = encode(&Message::Hello(Hello {
        document: letter(),
        program_run: [9; 8],
        step_formats: vec![1],
    }));
    // A byte a second is not quiet (D3164); the hello is still not whole after 5 s.
    for &byte in &hello[..6] {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let _ = other.writer.write_all(&[byte]).await;
    }
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Limit));
}

#[tokio::test]
async fn an_end_of_another_major_version_is_closed_without_a_frame() {
    let scratch = Scratch::new("version");
    let (mut other, ended) = listening(scratch.documents(&[]));
    other.writer.write_all(b"claudia\0\x00\x01\x00\x00").await.unwrap();
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Version));
    other.incoming.preamble().await.unwrap();
    assert_eq!(other.incoming.next().await, Err(Ended::Broken));
}

#[test]
fn steps_go_in_frames_of_a_parts_size_or_one_larger_step_alone() {
    let step = |bytes: usize| SealedStep {
        id: Dot {
            opening: OpeningId::from_random(1),
            counter: 1,
        },
        bytes: vec![1; bytes],
    };
    let sizes = |frames: Vec<Vec<SealedStep>>| -> Vec<usize> { frames.iter().map(Vec::len).collect() };
    assert_eq!(sizes(frames_of(Vec::new())), Vec::<usize>::new());
    assert_eq!(sizes(frames_of(vec![step(1); PART_STEPS + 1])), [PART_STEPS, 1]);
    let half = PART_BYTES / 2;
    assert_eq!(sizes(frames_of(vec![step(half), step(half), step(1)])), [2, 1]);
    assert_eq!(
        sizes(frames_of(vec![step(1), step(PART_BYTES + 1), step(1)])),
        [1, 1, 1]
    );
}

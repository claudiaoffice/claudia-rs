//! One end of a connection against a scripted other end, on a stream in memory: the hellos, catch-up one part per
//! have, caught up, live steps, and the closing reasons (D3161–D3163).

use std::path::PathBuf;

use claudia_core::replication::{AllowAll, Dot, Key, OpeningId, Primitive, Primitives, Replica, VersionVector};
use claudia_core::storage::{STEP_FORMAT, Store};
use claudia_document_file::JsonLinesStore;
use tokio::io::{AsyncWriteExt, DuplexStream, ReadHalf, WriteHalf, duplex};

use super::*;
use crate::connection::caps::{Admissions, ListenerCaps};
use crate::connection::kept::KeptConnections;
use crate::connection::testing::{Bytes, PlayedEnd, device_key};
use crate::connection::wire::{ConnectionEnd, DocumentNaming, Hello};
use crate::documents::Documents;
use crate::program::{DataFolder, DocumentId};

mod buffer_share;
mod dialling_end;
mod twice;
mod when_the_document_host_ends;

/// The document of the tests, named by the dot of its creating step, which `steps_of_a_peer` makes.
const LETTER: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x4d),
    counter: 1,
});

/// The dot of the creating step of [`LETTER`].
fn letter() -> Dot {
    Dot {
        opening: OpeningId::from_random(0x4d),
        counter: 1,
    }
}

/// Another document, which no device of the tests has.
const MEMO: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x4e),
    counter: 1,
});

/// The number of the scripted device, a place of the one under test.
const PLACE: u8 = 5;

/// Where every connection of the tests comes from.
fn somewhere() -> SocketAddr {
    SocketAddr::from(([10, 0, 0, 9], 50_000))
}

/// The listening end, admitted under caps of its own.
fn listener() -> Side {
    let admissions = Admissions::new(ListenerCaps::default());
    Side::Listener {
        in_hello: admissions.admit([10, 0, 0, 9].into()).unwrap().in_hello,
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

    /// The documents of the folder, after the document [`LETTER`] was given its creating step and those of `steps` after
    /// it.
    fn documents(&self, steps: &[SealedStep]) -> Documents {
        let mut store = crate::claudia_file::open(&self.0, &LETTER.to_string()).unwrap();
        let creating = steps_of_a_peer(0).remove(0);
        // It is there already for the second connection of a test.
        if store.step(creating.id).unwrap().is_none() {
            store.append(creating).unwrap();
        }
        for step in steps.iter().skip(1) {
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
    let mut other = Replica::new(OpeningId::from_random(77));
    let author = crate::signed_in::founding_author(LETTER);
    let typing = || {
        Primitives(vec![Primitive::Insert {
            sequence: Key::of_document("body"),
            after: None,
            text: "a".into(),
        }])
    };
    let mut steps = vec![
        other
            .create(author, 0, Primitives::default(), &AllowAll)
            .unwrap()
            .clone(),
    ];
    for _ in 0..more {
        steps.push(other.make(author, 0, typing(), &AllowAll).unwrap().clone());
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
    /// Its end of the stream, until it is secure.
    stream: Option<DuplexStream>,
    incoming: Option<Incoming<ReadHalf<Box<dyn Bytes>>>>,
    writer: Option<WriteHalf<Box<dyn Bytes>>>,
    /// How it names documents, once the connection is secure.
    naming: Option<DocumentNaming>,
    /// When it last wrote a message: it pings a second after, as a real end does (D3164).
    last_write: tokio::time::Instant,
}

impl Scripted {
    fn on(stream: DuplexStream) -> Self {
        Self {
            stream: Some(stream),
            incoming: None,
            writer: None,
            naming: None,
            last_write: tokio::time::Instant::now(),
        }
    }

    async fn write_bytes(&mut self, bytes: &[u8]) {
        let writer = self.writer.as_mut().unwrap();
        writer.write_all(bytes).await.unwrap();
        writer.flush().await.unwrap();
    }

    async fn write(&mut self, message: &Message) {
        self.write_bytes(&encode(message)).await;
        self.last_write = tokio::time::Instant::now();
    }

    /// Reads the next frame, pinging a second after it last wrote, as a real end does whatever it reads (D3164):
    /// otherwise the end under test closes the connection "quiet" while this end only reads, as on a slow disk.
    async fn read(&mut self) -> Received {
        loop {
            let ping_at = self.last_write + crate::connection::PING_AFTER;
            tokio::select! {
                received = self.incoming.as_mut().unwrap().next() => return received.unwrap(),
                () = tokio::time::sleep_until(ping_at) => {
                    // Fails when the other end has just closed: what it said before is still to be read.
                    let _ = self.writer.as_mut().unwrap().write_all(&encode(&Message::Ping)).await;
                    self.last_write = tokio::time::Instant::now();
                }
            }
        }
    }

    /// Reads the next message other than a ping.
    async fn message(&mut self) -> Message {
        loop {
            match self.read().await {
                // Presence and
                // previews come first and on every change: the tests of them read them.
                Received::Message(Message::Ping | Message::Presence { .. } | Message::Preview { .. }) => {}
                Received::Message(message) => return message,
                other @ Received::Unknown(_) => panic!("not a message: {other:?}"),
            }
        }
    }

    /// Sends the preamble and a hello for [`LETTER`] with `formats`, and reads the other end's.
    async fn hellos(&mut self, formats: Vec<u8>) -> Hello {
        self.hellos_as([9; 8], formats).await
    }

    /// As [`hellos`](Self::hellos), as the program run `run`.
    async fn hellos_as(&mut self, run: [u8; 8], formats: Vec<u8>) -> Hello {
        self.preambles(ConnectionEnd::Dialler).await;
        self.say_hello(LETTER, run, formats).await;
        let Message::Hello(hello) = self.message().await else {
            panic!("a hello first");
        };
        hello
    }

    /// Secures the connection as `end` and exchanges the preambles: from then on it can name documents.
    async fn preambles(&mut self, end: ConnectionEnd) {
        self.preambles_as(end, PLACE).await;
    }

    /// As [`preambles`](Self::preambles), as the device `number`.
    async fn preambles_as(&mut self, end: ConnectionEnd, number: u8) {
        let played = PlayedEnd::meet(self.stream.take().unwrap(), end, &device_key(number)).await;
        self.incoming = Some(played.incoming);
        self.writer = Some(played.writer);
        self.naming = Some(played.naming);
    }

    /// Sends a hello for `document`, after the preambles.
    async fn say_hello(&mut self, document: DocumentId, program_run: [u8; 8], step_formats: Vec<u8>) {
        let hello = Hello {
            document: self.naming.unwrap().ours(document),
            program_run,
            step_formats,
        };
        self.write(&Message::Hello(hello)).await;
    }

    /// The hellos, then the other end's first have.
    async fn met(&mut self) -> Have {
        self.hellos(vec![STEP_FORMAT]).await;
        assert!(matches!(self.message().await, Message::PeopleHave(_)));
        let Message::Have(have) = self.message().await else {
            panic!("a have after the hello");
        };
        have
    }
}

/// The end under test, which knows the scripted device.
fn this_end(documents: std::sync::Arc<Documents>, kept: std::sync::Arc<KeptConnections>) -> ThisEnd<JsonLinesStore> {
    let known = std::sync::Arc::into_inner(ThisEnd::knowing(documents, device_key(PLACE).id(), None)).unwrap();
    ThisEnd { kept, ..known }
}

/// A connection whose listening end runs against `documents`, its other end scripted; its end comes on the handle.
fn listening(documents: Documents) -> (Scripted, tokio::task::JoinHandle<Ended>) {
    listening_on(std::sync::Arc::new(documents))
}

/// As [`listening`], on documents the test keeps too.
fn listening_on(documents: std::sync::Arc<Documents>) -> (Scripted, tokio::task::JoinHandle<Ended>) {
    listening_kept(documents, KeptConnections::new())
}

/// As [`listening_on`], keeping connections in `kept`.
fn listening_kept(
    documents: std::sync::Arc<Documents>,
    kept: std::sync::Arc<KeptConnections>,
) -> (Scripted, tokio::task::JoinHandle<Ended>) {
    let (ours, theirs) = duplex(1 << 20);
    let this = this_end(documents, kept);
    let ended = tokio::spawn(async move { run(ours, somewhere(), &this, listener()).await });
    (Scripted::on(theirs), ended)
}

/// An end that is no device cannot make the other keep a long frame before it said what it is (D3165).
#[tokio::test]
async fn a_frame_before_the_hello_longer_than_a_hellos_limit_is_closed_limit() {
    let scratch = Scratch::new("long-hello");
    let (mut other, ended) = listening(scratch.documents(&[]));
    other.preambles(ConnectionEnd::Dialler).await;
    let longer = u32::try_from(crate::connection::wire::HELLO_FRAME_LIMIT + 1).unwrap();
    other.write_bytes(&longer.to_be_bytes()).await;
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Limit));
}

#[tokio::test]
async fn a_step_with_more_parents_than_the_limit_is_taken_in_and_the_connection_goes_on() {
    let scratch = Scratch::new("parents");
    let (mut other, ended) = listening(scratch.documents(&[]));
    other.met().await;
    let mut step = steps_of_a_peer(1)[1].unseal().unwrap();
    step.parents = vec![step.parents[0]; 1025];
    let id = step.id;
    other.write(&Message::Steps(vec![SealedStep::seal(&step)])).await;
    while !matches!(other.message().await, Message::Have(have) if have.steps.contains(id)) {}
    assert!(!ended.is_finished());
}

#[tokio::test]
async fn the_listener_answers_a_hello_for_a_document_here_with_its_own_and_its_have() {
    let scratch = Scratch::new("hello");
    let steps = steps_of_a_peer(1);
    let documents = scratch.documents(&steps);
    let run_id = documents.program_run_id(LETTER).unwrap();
    let (mut other, _ended) = listening(documents);
    let hello = other.hellos(vec![STEP_FORMAT]).await;
    assert_eq!(
        hello,
        Hello {
            document: other.naming.unwrap().theirs(LETTER),
            program_run: run_id.to_bytes(),
            step_formats: vec![STEP_FORMAT],
        }
    );
    assert!(matches!(other.message().await, Message::PeopleHave(_)));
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

/// Also: a burst of 202 steps typed while the connection reads does not drop it as fallen behind (D3081), as the
/// document host lets the connection's task drain its channel between steps.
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
    // Typed from a task of its own, so that the other end reads, and pings, while the device stores them, which on a
    // slow disk takes longer than a connection may stay quiet (D3164).
    let typed = steps[2..].to_vec();
    tokio::spawn(async move {
        for step in typed {
            typing.receive(step).await;
        }
    });
    let mut live = Vec::new();
    while live.len() < steps.len() - 2 {
        match other.message().await {
            Message::Steps(frame) => live.extend(frame),
            other => panic!("steps, not {other:?}"),
        }
    }
    other.write(&Message::Have(have_of(&steps[..1]))).await;
    let mut asked_anew = Vec::new();
    while asked_anew.len() < steps.len() - 1 {
        match other.message().await {
            Message::Steps(frame) => asked_anew.extend(frame),
            other => panic!("every part, with no have message between, not {other:?}"),
        }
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
    other.preambles(ConnectionEnd::Dialler).await;
    other.say_hello(MEMO, [9; 8], vec![STEP_FORMAT]).await;
    assert_eq!(other.message().await, Message::Closing(ClosingReason::NotHere));
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::NotHere));
    assert_eq!(documents.known(), 0);
}

#[tokio::test]
async fn an_end_that_reads_none_of_the_step_formats_here_is_closed_step_format() {
    let scratch = Scratch::new("format");
    let (mut other, ended) = listening(scratch.documents(&[]));
    other.hellos(vec![STEP_FORMAT - 1, STEP_FORMAT + 1]).await;
    assert_eq!(other.message().await, Message::Closing(ClosingReason::StepFormat));
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::StepFormat));
}

#[tokio::test]
async fn an_end_that_reached_itself_closes_self() {
    let scratch = Scratch::new("self");
    let documents = scratch.documents(&[]);
    let (ours, theirs) = duplex(1 << 16);
    let this = this_end(std::sync::Arc::new(documents), KeptConnections::new());
    // Knowing its own id takes a hand-written `places.toml`.
    let device = this.places.this_device().id;
    this.places.know(device, None);
    let dialler = Side::Dialler {
        document: LETTER,
        device,
    };
    let (this_end_ended, listened) = tokio::join!(
        run(ours, somewhere(), &this, dialler),
        run(theirs, somewhere(), &this, listener()),
    );
    assert_eq!(this_end_ended, Ended::Closed(ClosingReason::ReachedItself));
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
async fn bytes_that_are_no_lock_entry_close_the_connection_malformed() {
    let scratch = Scratch::new("malformed-locks");
    let (mut other, ended) = listening(scratch.documents(&[]));
    other.met().await;
    let damaged = claudia_core::storage::SealedLock {
        id: steps_of_a_peer(0)[0].id,
        bytes: vec![0xff, 0],
    };
    other
        .write(&Message::Locks(LockEntries {
            entries: vec![damaged],
            floor: None,
        }))
        .await;
    assert_eq!(other.message().await, Message::Closing(ClosingReason::Malformed));
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Malformed));
}

#[tokio::test]
async fn a_second_hello_is_malformed_and_a_closing_ends_the_connection() {
    let scratch = Scratch::new("second-hello");
    let (mut other, ended) = listening(scratch.documents(&[]));
    let hello = other.hellos(vec![STEP_FORMAT]).await;
    other.write(&Message::Hello(hello)).await;
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Malformed));
    let (mut other, ended) = listening(scratch.documents(&[]));
    other.met().await;
    other.write(&Message::Closing(ClosingReason::Stopping)).await;
    assert_eq!(ended.await.unwrap(), Ended::ClosedByOther(ClosingReason::Stopping));
}

/// A kind this version does not know is passed over and the connection goes on (D3160).
#[tokio::test]
async fn unknown_kinds_are_passed_over_and_the_connection_goes_on() {
    let scratch = Scratch::new("not-built");
    let steps = steps_of_a_peer(1);
    let (mut other, _ended) = listening(scratch.documents(&steps));
    other.met().await;
    other.write_bytes(&[0, 0, 0, 1, 99]).await;
    other.write(&Message::Ping).await;
    other.write(&Message::Have(Have::default())).await;
    assert_eq!(other.message().await, Message::Steps(steps));
}

/// A presence over the limit is not kept, and the connection stays (D3163); the device's own presence goes before
/// catch-up (D3162).
#[tokio::test]
async fn a_presence_over_the_limit_is_passed_over_and_presence_goes_before_catch_up() {
    let scratch = Scratch::new("presence-limit");
    let steps = steps_of_a_peer(1);
    let mut store = crate::claudia_file::open(&scratch.0, &LETTER.to_string()).unwrap();
    crate::signed_in::add_people(&mut store, LETTER);
    drop(store);
    let documents = std::sync::Arc::new(scratch.documents(&steps));
    // Of who is signed in: a locked document has nobody in it.
    let _window = crate::signed_in::window(&documents, LETTER).await.unwrap();
    let (mut other, _ended) = listening_on(documents);
    other.met().await;
    other
        .write(&Message::Presence {
            opening: OpeningId::from_random(5),
            number: 1,
            body: vec![1; crate::host::SEALED_BODY_LIMIT + 1],
        })
        .await;
    other.write(&Message::Have(Have::default())).await;
    let first = loop {
        match other.read().await {
            Received::Message(Message::Ping) => {}
            received => break received,
        }
    };
    assert!(
        matches!(first, Received::Message(Message::Presence { .. })),
        "{first:?}"
    );
    assert_eq!(other.message().await, Message::Steps(steps));
}

#[test]
fn a_presence_or_preview_of_the_limits_size_is_kept_and_none_over_it() {
    for (over, bytes) in [
        (false, 0),
        (false, SEALED_BODY_LIMIT),
        (true, SEALED_BODY_LIMIT + 1),
        (true, 2 * SEALED_BODY_LIMIT),
    ] {
        let (opening, body) = (OpeningId::from_random(5), vec![1; bytes]);
        let claim = Dot { opening, counter: 1 };
        let preview = PeerPlace::Preview {
            claim,
            number: 1,
            body: body.clone(),
        };
        for place in [
            PeerPlace::Presence {
                opening,
                number: 1,
                body,
            },
            preview,
        ] {
            assert_eq!(is_over_the_limit(&place), over, "{bytes}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn an_end_whose_hello_does_not_come_within_5_seconds_is_closed_limit() {
    let scratch = Scratch::new("slow-hello");
    let (mut other, ended) = listening(scratch.documents(&[]));
    other.preambles(ConnectionEnd::Dialler).await;
    let hello = encode(&Message::Hello(Hello {
        document: other.naming.unwrap().ours(LETTER),
        program_run: [9; 8],
        step_formats: vec![STEP_FORMAT],
    }));
    // A byte a second is not quiet (D3164); the hello is still not whole after 5 s.
    for &byte in &hello[..6] {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let writer = other.writer.as_mut().unwrap();
        let _ = writer.write_all(&[byte]).await;
        let _ = writer.flush().await;
    }
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Limit));
}

#[tokio::test]
async fn an_end_of_another_version_is_closed_without_a_frame() {
    let scratch = Scratch::new("version");
    let (mut other, ended) = listening(scratch.documents(&[]));
    let stream = other.stream.take().unwrap();
    let mut played = PlayedEnd::secure(stream, ConnectionEnd::Dialler, &device_key(PLACE)).await;
    played.writer.write_all(b"claudia\0\x00\x02\x00\x00").await.unwrap();
    played.writer.flush().await.unwrap();
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Version));
    played.incoming.preamble().await.unwrap();
    assert_eq!(played.incoming.next().await, Err(Ended::Broken));
}

/// An end that says nothing during TLS is quiet as at any other time (D3164). A dialler dials it again at once: it may only
/// have slept.
#[tokio::test(start_paused = true)]
async fn an_end_that_never_begins_tls_is_quiet_after_3_seconds() {
    let scratch = Scratch::new("no-tls");
    let started = Instant::now();
    let (_other, ended) = listening(scratch.documents(&[]));
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Quiet));
    assert_eq!(started.elapsed(), QUIET_AFTER);
}

/// The 5 s are for TLS too: an end that says a byte now and then is let go all the same (D3163).
#[tokio::test(start_paused = true)]
async fn an_end_that_takes_too_long_for_tls_is_let_go_after_5_seconds() {
    let scratch = Scratch::new("slow-tls");
    let started = Instant::now();
    let (mut other, ended) = listening(scratch.documents(&[]));
    let mut stream = other.stream.take().unwrap();
    // The start of a long record of TLS.
    for byte in [0x16, 3, 1, 1] {
        stream.write_u8(byte).await.unwrap();
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    stream.write_u8(0).await.unwrap();
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Limit));
    assert_eq!(started.elapsed(), HELLO_WITHIN);
}

/// TLS and the hello have the 5 s together: what one takes, the other lacks.
#[tokio::test(start_paused = true)]
async fn the_time_that_tls_takes_is_taken_from_the_hellos() {
    let scratch = Scratch::new("late-tls");
    let started = Instant::now();
    let (mut other, ended) = listening(scratch.documents(&[]));
    tokio::time::sleep(Duration::from_secs(2)).await;
    other.preambles(ConnectionEnd::Dialler).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    other.write(&Message::Ping).await;
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Limit));
    assert_eq!(started.elapsed(), HELLO_WITHIN);
}

/// Must not break: E18.14. The key risk of being reached on the network: a stranger learns which documents are here
/// (D3187).
#[tokio::test]
async fn must_not_break_a_stranger_is_told_the_same_whether_the_document_is_here_or_not() {
    let scratch = Scratch::new("stranger");
    let documents = std::sync::Arc::new(scratch.documents(&[]));
    for document in [LETTER, MEMO] {
        let (mut other, ended) = listening_on(std::sync::Arc::clone(&documents));
        other.preambles_as(ConnectionEnd::Dialler, 6).await;
        let hello = Hello {
            document: other.naming.unwrap().ours(document),
            program_run: [9; 8],
            step_formats: vec![STEP_FORMAT],
        };
        other.write(&Message::Hello(hello)).await;
        assert_eq!(other.message().await, Message::Closing(ClosingReason::NotHere));
        assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::NotHere));
    }
}

/// A second hello, and every message of a place connection.
#[tokio::test]
async fn what_belongs_on_no_document_connection_is_malformed_there() {
    use crate::connection::wire::OfferId;
    let scratch = Scratch::new("not-a-document-message");
    let documents = std::sync::Arc::new(scratch.documents(&[]));
    for message in [Message::Tags(Vec::new()), Message::OfferWithdrawn(OfferId([1; 16]))] {
        let (mut other, ended) = listening_on(std::sync::Arc::clone(&documents));
        other.met().await;
        other.write(&message).await;
        assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Malformed));
    }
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

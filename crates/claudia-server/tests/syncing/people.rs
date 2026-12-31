//! People records and key slots between devices (Taiga #1204, D3203): each reaches every device once, and before any step.

#![expect(clippy::panic, reason = "a helper of the tests, where a panic is the failure wanted")]

use claudia_core::replication::{Dot, OpeningId};
use claudia_core::storage::Store;
use claudia_document_file::read;
use claudia_server::connection::wire::{ClosingReason, Message, encode};
use claudia_server::host::{Have, PeopleBytes, PeopleHave};
use claudia_server::program::DocumentId;
use tokio::net::TcpListener;

use crate::devices::scripted::Scripted;
use crate::devices::scripted_place::ScriptedPlace;
use crate::devices::{Author, Device, creating_step, document};
use crate::first_replica::accept_for;

/// A document no device of these tests holds.
const ELSEWHERE: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x99),
    counter: 1,
});

/// A people record and a key slot that say `text`: none of the document's users made them.
fn people(text: &str) -> PeopleBytes {
    PeopleBytes {
        records: vec![format!("record of {text}").into_bytes()],
        key_slots: vec![format!("slot of {text}").into_bytes()],
        ..PeopleBytes::default()
    }
}

impl Scripted {
    /// Reads until the device closes the connection, which must be for a limit.
    async fn closes_limit(&mut self) {
        loop {
            match self.message().await {
                Message::Closing(reason) => return assert_eq!(reason, ClosingReason::Limit),
                Message::CaughtUp | Message::Have(_) | Message::PeopleHave(_) => {}
                other => panic!("not before a closing: {other:?}"),
            }
        }
    }
}

/// The people every device of these tests has from the start, and `all`, as one, each list in the order given.
fn together(all: &[PeopleBytes]) -> PeopleBytes {
    let all = [&[crate::signed_in::founder(document()).people.clone()], all].concat();
    PeopleBytes {
        records: all.iter().flat_map(|people| people.records.clone()).collect(),
        key_slots: all.iter().flat_map(|people| people.key_slots.clone()).collect(),
        ..PeopleBytes::default()
    }
}

/// Must not break: E18.14. The key risk of people beside the steps: one that a device made while the others were connected,
/// or before, does not reach them all, so that Ben can't open the document on one of them.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_people_reach_every_device_of_a_chain_whenever_they_were_made() {
    let a = Device::start("a", &[], &[]).await;
    a.adds_people(people("Ana")).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    b.adds_people(people("Ben")).await;
    let c = Device::start("c", &[], &[b.address()]).await;
    for device in [&a, &b, &c] {
        device.has_people(&together(&[people("Ana"), people("Ben")])).await;
    }
    c.adds_people(people("Carol")).await;
    for device in [&a, &b, &c] {
        let all = [people("Ana"), people("Ben"), people("Carol")];
        device.has_people(&together(&all)).await;
    }
}

/// Must not break: E18.14. The key risk of a first replica: the text is on Ben's laptop, and what lets him in is not. So the
/// people come before the first step, on the wire and in the file.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_first_replica_has_the_people_before_its_first_step() {
    let a = Device::start("a", &[], &[]).await;
    let (thesis, _) = a.create_called("Thesis").await;
    let mut ben = Scripted::dial(a.address(), thesis).await;
    assert!(ben.hears_hello_for(thesis).await);
    assert_ne!(ben.people_have().await, PeopleHave::default());
    ben.send(&Message::PeopleHave(PeopleHave::default())).await;
    ben.send(&Message::Have(Have::default())).await;
    let mut came = Vec::new();
    loop {
        match ben.message().await {
            Message::People(people) => came.push(people),
            Message::Steps(_) => break,
            _ => {}
        }
    }
    let [came] = &came[..] else {
        panic!("all of them in one message, not {came:?}");
    };
    assert_eq!((came.records.len(), came.key_slots.len()), (4, 8), "a new document's");

    let b = Device::start("b", &[], &[a.address()]).await;
    a.sends(thesis, &b).await;
    drop(b.window_on(thesis).await);
    let file = std::fs::read_to_string(b.data().join("Claudia").join("Thesis.claudia")).unwrap();
    let kinds: Vec<&str> = file.lines().skip(1).filter_map(|line| line.split('"').nth(3)).collect();
    assert_eq!(kinds[0], "cover", "what it was offered with");
    assert_eq!(kinds[1], "epoch-keys");
    assert_eq!(kinds[2..6], ["people"; 4]);
    assert_eq!(kinds[6..14], ["key-slot"; 8]);
    assert_eq!(kinds[14..16], ["opening", "step"]);
}

/// What came before the document is kept only while its connection lasts, and only so much of it.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_first_replica_keeps_at_most_16_mebibytes_of_people_before_its_document_came() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let b = Device::start("b", &[], &[]).await;
    // Made before the two meet: it takes a slow machine seconds, in which the peer sends nothing and would count as quiet.
    let large = (0..4).flat_map(|byte| {
        encode(&Message::People(PeopleBytes {
            records: vec![vec![byte; 4 * 1024 * 1024]],
            ..PeopleBytes::default()
        }))
    });
    let large: Vec<u8> = large.collect();
    let _place = ScriptedPlace::new(b.address(), listener.local_addr().unwrap().port(), ELSEWHERE).await;
    let mut peer = accept_for(&listener, ELSEWHERE).await;
    assert_eq!(peer.people_have().await, PeopleHave::default());
    assert!(peer.writes(&large).await);
    // Answered in the order sent: all four were kept.
    peer.send(&Message::Have(Have::default())).await;
    loop {
        match peer.message().await {
            Message::CaughtUp => break,
            other => assert!(matches!(other, Message::Have(_)), "{other:?}"),
        }
    }
    peer.send(&Message::People(people("one more"))).await;
    peer.closes_limit().await;
}

/// Refused as it comes, not when the document does, so that nothing that came with it is lost unseen.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_first_replica_refuses_a_people_record_over_4_mebibytes() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let b = Device::start("b", &[], &[]).await;
    // Made before the two meet, as above.
    let over = encode(&Message::People(PeopleBytes {
        records: vec![b"Ana".to_vec(), vec![1; 4 * 1024 * 1024 + 1]],
        ..PeopleBytes::default()
    }));
    let _place = ScriptedPlace::new(b.address(), listener.local_addr().unwrap().port(), ELSEWHERE).await;
    let mut peer = accept_for(&listener, ELSEWHERE).await;
    assert!(peer.writes(&over).await);
    peer.closes_limit().await;
}

/// People come beside steps typed at the same time, and change neither them nor their order.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn people_and_steps_made_at_once_all_arrive() {
    let a = Device::start("a", &[], &[]).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    let steps = Author::new().types("a", 5);
    tokio::join!(
        a.types(&steps),
        a.adds_people(people("Ana")),
        b.adds_people(people("Ben"))
    );
    b.has(&steps).await;
    for device in [&a, &b] {
        device.has_people(&together(&[people("Ana"), people("Ben")])).await;
    }
    let store = read(&b.file()).unwrap();
    assert_eq!(store.step(creating_step().id).unwrap(), Some(creating_step()));
}

//! People records and key slots between devices (Taiga #1204, D3203): each reaches every device once, and before any step.

use claudia_core::storage::Store;
use claudia_document_file::read;
use claudia_server::connection::wire::Message;
use claudia_server::host::{Have, PeopleBytes, PeopleHave};
use tokio::net::TcpListener;

use crate::devices::scripted::Scripted;
use crate::devices::{Author, DOCUMENT, Device, creating_step};
use crate::first_replica::accept_for;

/// A people record and a key slot that say `text`: what is in them is Taiga #1215's.
fn people(text: &str) -> PeopleBytes {
    PeopleBytes {
        records: vec![format!("record of {text}").into_bytes()],
        key_slots: vec![format!("slot of {text}").into_bytes()],
    }
}

/// `all` as one, each list in the order given.
fn together(all: &[PeopleBytes]) -> PeopleBytes {
    PeopleBytes {
        records: all.iter().flat_map(|people| people.records.clone()).collect(),
        key_slots: all.iter().flat_map(|people| people.key_slots.clone()).collect(),
    }
}

/// Must not break: E18.14. The key risk of people beside the steps: one that a device made while the others were connected,
/// or before, does not reach them all, so that Ben can't open the document on one of them.
#[tokio::test]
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
#[tokio::test]
async fn must_not_break_a_first_replica_has_the_people_before_its_first_step() {
    let a = Device::start("a", &[], &[]).await;
    let (thesis, _) = a.create_called("Thesis").await;
    a.adds_people_to(thesis, people("Ana")).await;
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
    assert_eq!(came, [people("Ana")]);

    let b = Device::start("b", &[], &[a.address()]).await;
    drop(b.window_on(thesis).await);
    let file = std::fs::read_to_string(b.data().join("Claudia").join("Thesis.claudia")).unwrap();
    let kinds: Vec<&str> = file.lines().skip(1).filter_map(|line| line.split('"').nth(3)).collect();
    assert_eq!(kinds[..3], ["people", "key-slot", "step"]);
}

/// What came before the document is kept only while its connection lasts, and only so much of it.
#[tokio::test]
async fn a_first_replica_keeps_at_most_16_mebibytes_of_people_before_its_document_came() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let b = Device::start("b", &[], &[listener.local_addr().unwrap()]).await;
    let other = claudia_server::program::DocumentId::of_creating_step(claudia_core::replication::Dot {
        opening: claudia_core::replication::OpeningId::from_random(0x99),
        counter: 1,
    });
    b.open_first_replica(other);
    let mut peer = accept_for(&listener, other).await;
    assert_eq!(peer.people_have().await, PeopleHave::default());
    for byte in 0..4 {
        let large = PeopleBytes {
            records: vec![vec![byte; 4 * 1024 * 1024]],
            ..PeopleBytes::default()
        };
        peer.send(&Message::People(large)).await;
    }
    peer.send(&Message::Have(Have::default())).await;
    peer.send(&Message::People(people("one more"))).await;
    loop {
        match peer.message().await {
            Message::Closing(reason) => {
                assert_eq!(reason, claudia_server::connection::wire::ClosingReason::Limit);
                break;
            }
            Message::CaughtUp => {}
            other => assert!(matches!(other, Message::Have(_)), "{other:?}"),
        }
    }
}

/// People come beside steps typed at the same time, and change neither them nor their order.
#[tokio::test]
async fn people_and_steps_made_at_once_all_arrive() {
    let a = Device::start("a", &[], &[]).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    let steps = Author::new(10).types("a", 5);
    tokio::join!(
        a.types(&steps),
        a.adds_people(people("Ana")),
        b.adds_people(people("Ben"))
    );
    b.has(&steps).await;
    for device in [&a, &b] {
        device.has_people(&together(&[people("Ana"), people("Ben")])).await;
    }
    let store = read(&b.file_of(DOCUMENT)).unwrap();
    assert_eq!(store.step(creating_step().id).unwrap(), Some(creating_step()));
}

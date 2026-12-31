//! A first replica (Taiga #1062, the design skeleton's §2.8): a document made on one device gets a full replica on
//! another, from any device that has it; what comes first must be the document's own creating step (D3110); and an id
//! that no device sends leaves nothing on the disk.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use claudia_encrypt::PasswordCost;
use std::sync::Arc;
use std::time::Duration;

use claudia_core::replication::{Dot, OpeningId};
use claudia_server::Error;
use claudia_server::connection::wire::{ClosingReason, ConnectionEnd, DeviceHello, Message};
use claudia_server::documents::{Documents, FetchEnded};
use claudia_server::host::Have;
use claudia_server::program::{DataFolder, DocumentId};
use tokio::net::{TcpListener, TcpStream};

use crate::common::Scratch;
use crate::devices::creating_step_of;
use crate::devices::scripted::Scripted;
use crate::devices::scripted_place::ScriptedPlace;
use crate::devices::{Author, Device, creating_step, long_text};
use crate::steps::listener;

/// A document no device of these tests holds.
const ELSEWHERE: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x2),
    counter: 1,
});

/// Must not break: E18.9. The key risk of a first replica: a document made on one device gets a full replica on a
/// second, and on a third from the second only, as a replica never needs the author of a step; and from then on they
/// sync like any peers (Taiga #1062).
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_document_made_on_one_device_gets_full_replicas_on_a_second_and_a_third_from_the_second() {
    let a = Device::start("a", &[], &[]).await;
    let (created, file) = a.create().await;
    let mut ana = Author::of(&creating_step_of(created, &file));
    // More than one part of catch-up (D3162).
    let written = ana.types(&long_text(), 4);
    a.types_into(created, &written).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    a.sends(created, &b).await;
    // Welcomed once caught up, with all of it.
    let window = b.window_on(created).await;
    assert!(written.iter().all(|step| window.version_vector().contains(step.id)));
    assert!(b.holds(created));
    // B passes it on with no window open (the design skeleton's Q2).
    drop(window);
    let c = Device::start("c", &[], &[b.address()]).await;
    b.sends(created, &c).await;
    c.has_in(created, &written).await;
    let typed = ana.types("a", 2);
    a.types_into(created, &typed).await;
    b.has_in(created, &typed).await;
    c.has_in(created, &typed).await;
    let main = a.main_of(created).await;
    assert_eq!(b.main_of(created).await, main);
    assert_eq!(c.main_of(created).await, main);
}

/// Must not break: E18.13. The key risk of a document fetched from another device: were it opened under the opening that
/// created it, both devices would give one id to different steps, and their documents would part for good (D3074).
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_first_replica_has_an_opening_of_its_own_from_the_start() {
    let a = Device::start("a", &[], &[]).await;
    let (created, _) = a.create().await;
    let b = Device::start("b", &[], &[a.address()]).await;
    a.sends(created, &b).await;
    let window = b.window_on(created).await;
    let [ben] = window.welcome().present.as_slice() else {
        panic!("one author is present: {:?}", window.welcome().present);
    };
    assert_ne!(ben.opening, created.creating_step().opening);
}

/// The names of the claudia files in the working folder of the device on the data folder `data`, in order.
fn claudia_files(data: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(data.join("Claudia"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    names
}

/// A document from another device is one file in the working folder too, called as the document is (D3220, D3221).
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_document_from_another_device_is_a_file_called_as_the_document() {
    let a = Device::start("a", &[], &[]).await;
    let (thesis, _) = a.create_called("Thesis").await;
    let (second, _) = a.create_called("Thesis").await;
    let b = Device::start("b", &[], &[a.address()]).await;
    a.sends(thesis, &b).await;
    drop(b.window_on(thesis).await);
    a.sends(second, &b).await;
    drop(b.window_on(second).await);
    // Beside the one every device has, called by its id, another in every run.
    let own = format!("{}.claudia", crate::devices::document());
    let mut files = claudia_files(b.data());
    files.retain(|file| *file != own);
    assert_eq!(files, ["Thesis 2.claudia", "Thesis.claudia"]);
}

/// A file put back while claudia runs is the document, also when Ben accepts it before the folder is next looked at: nothing is fetched beside it, and what Ben had not finished typing stays.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_file_put_back_is_not_fetched_a_second_time() {
    let a = Device::start("a", &[], &[]).await;
    let (thesis, _) = a.create_called("Thesis").await;
    let b = Device::start("b", &[], &[a.address()]).await;
    a.sends(thesis, &b).await;
    drop(b.window_on(thesis).await);
    let data = b.stopped().await;
    let (file, away) = (
        data.path().join("Claudia").join("Thesis.claudia"),
        data.path().join("away"),
    );
    let place = data
        .path()
        .join("documents")
        .join(thesis.to_string())
        .join("replica.toml");
    let replica = std::fs::read(&place).unwrap();
    std::fs::rename(&file, &away).unwrap();
    let b = Device::start_again(data, &[a.address()]).await;
    std::fs::rename(&away, &file).unwrap();
    a.sends(thesis, &b).await;
    // It may still be being copied: the window is asked to come again, as its web does by itself (D3225).
    let window = loop {
        match crate::signed_in::window(b.documents(), thesis).await {
            Err(claudia_server::Error::FileChanging) => tokio::time::sleep(std::time::Duration::from_millis(200)).await,
            answered => break answered.unwrap(),
        }
    };
    drop(window);
    assert_eq!(
        claudia_files(b.data())
            .iter()
            .filter(|name| name.starts_with("Thesis"))
            .count(),
        1
    );
    assert_eq!(
        std::fs::read(&place).unwrap(),
        replica,
        "what this device kept of it stays"
    );
}

/// A file that is there but cannot be read, as one of a newer claudia, is not gone: the document is refused, nothing is
/// fetched beside it, and what this device kept of it stays.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_document_whose_file_cannot_be_read_is_not_fetched_anew() {
    let a = Device::start("a", &[], &[]).await;
    let (thesis, _) = a.create_called("Thesis").await;
    let b = Device::start("b", &[], &[a.address()]).await;
    a.sends(thesis, &b).await;
    drop(b.window_on(thesis).await);
    let data = b.stopped().await;
    let folder = data.path().join("documents").join(thesis.to_string());
    std::fs::write(folder.join("session"), "typed and not finished").unwrap();
    let file = data.path().join("Claudia").join("Thesis.claudia");
    std::fs::write(&file, "{\"claudia\":9,\"kind\":\"document-store\"}\n").unwrap();
    let b = Device::start_again(data, &[a.address()]).await;
    a.sends_in_vain(thesis, &b).await;
    assert!(folder.join("session").exists());
    assert_eq!(
        claudia_files(b.data())
            .iter()
            .filter(|name| name.starts_with("Thesis"))
            .count(),
        1
    );
}

/// A document this device created in an opening that crashed, whose file is gone since, comes again from another device.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_document_created_here_in_an_opening_that_crashed_comes_again_from_another_device() {
    let a = Device::start("a", &[], &[]).await;
    let (thesis, _) = a.create_called("Thesis").await;
    let b = Device::start("b", &[], &[a.address()]).await;
    a.sends(thesis, &b).await;
    drop(b.window_on(thesis).await);
    drop(a.stopped().await);
    let data = b.stopped().await;
    // As if Ben had created it, and crashed before he ever closed it.
    let folder = data.path().join("documents").join(thesis.to_string());
    let creating = thesis.to_string();
    let (creating, _) = creating.split_once('-').unwrap();
    let list = format!("format = 1\n[[openings]]\nid = \"{creating}\"\nstate = \"running\"\n");
    let file = data.path().join("Claudia").join("Thesis.claudia");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let c = Device::start_holding("c", &[], &[(thesis, file.clone())], listener, &[]);
    std::fs::write(folder.join("openings.toml"), list).unwrap();
    std::fs::remove_file(&file).unwrap();
    let b = Device::start_again(data, &[c.address()]).await;
    c.sends(thesis, &b).await;
    assert_eq!(
        b.window_on(thesis).await.welcome().document_name.as_deref(),
        Some("Thesis")
    );
}

/// A document whose file Ben deleted comes again from the other device, as if new: what fitted only the deleted file is
/// gone, and what he made here before is still known as made here (D3220).
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_document_deleted_here_comes_again_from_another_device() {
    let a = Device::start("a", &[], &[]).await;
    let (thesis, _) = a.create_called("Thesis").await;
    let b = Device::start("b", &[], &[a.address()]).await;
    a.sends(thesis, &b).await;
    drop(b.window_on(thesis).await);
    let data = b.stopped().await;
    let folder = data.path().join("documents").join(thesis.to_string());
    let openings = std::fs::read_to_string(folder.join("openings.toml")).unwrap();
    let replica = std::fs::read(folder.join("replica.toml")).unwrap();
    std::fs::write(folder.join("session"), "fits only the file deleted").unwrap();
    std::fs::remove_file(data.path().join("Claudia").join("Thesis.claudia")).unwrap();
    let b = Device::start_again(data, &[a.address()]).await;
    a.sends(thesis, &b).await;
    let window = b.window_on(thesis).await;
    assert_eq!(window.welcome().document_name.as_deref(), Some("Thesis"));
    assert!(claudia_files(b.data()).contains(&"Thesis.claudia".to_owned()));
    let still = std::fs::read_to_string(folder.join("openings.toml")).unwrap();
    assert!(
        still.contains(openings.split_once("[[openings]]").unwrap().1),
        "what was made here is still known: {still}"
    );
    assert_ne!(std::fs::read(folder.join("replica.toml")).unwrap(), replica);
}

/// Ben accepted, and Ana's laptop went before anything came: a window waits for ten seconds, and nothing is on the disk.
#[tokio::test(start_paused = true)]
async fn a_window_for_a_document_that_does_not_come_is_refused_and_leaves_nothing_on_the_disk() {
    let scratch = Scratch::new("first-replica-nothing-comes");
    std::fs::create_dir_all(scratch.path()).unwrap();
    let documents = Documents::new(DataFolder::lock(scratch.path()).unwrap());
    let documents = Arc::new(documents.with_password_cost(PasswordCost::cheap()));
    let fetching = tokio::spawn({
        let documents = Arc::clone(&documents);
        async move { documents.fetch(ELSEWHERE).await }
    });
    while documents.here().is_empty() {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    let refused = crate::signed_in::window(&documents, ELSEWHERE).await;
    assert!(matches!(refused, Err(Error::NoSuchDocument)), "{refused:?}");
    assert!(!scratch.path().join("documents").join(ELSEWHERE.to_string()).exists());
    documents.stop().await;
    assert_eq!(fetching.await.unwrap(), FetchEnded::LookAgain, "to be looked at again");
}

/// A link to a document nobody sent asks no other device (D3212).
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_window_for_a_document_not_here_is_refused_at_once() {
    let scratch = Scratch::new("first-replica-not-started");
    std::fs::create_dir_all(scratch.path()).unwrap();
    let documents = Documents::new(DataFolder::lock(scratch.path()).unwrap()).with_password_cost(PasswordCost::cheap());
    let refused = crate::signed_in::window(&documents, ELSEWHERE).await;
    assert!(matches!(refused, Err(Error::NoSuchDocument)), "{refused:?}");
    assert!(documents.here().is_empty());
}

/// D3110 and Taiga #1046's note: a first replica takes in nothing before the document's own creating step; another
/// document's creating step closes the connection as malformed, and nothing is made on the disk.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_first_replica_sent_another_documents_creating_step_first_closes_the_connection_as_malformed() {
    let peer = listener().await;
    let b = Device::start("b", &[], &[]).await;
    let _place = ScriptedPlace::new(b.address(), peer.local_addr().unwrap().port(), ELSEWHERE).await;
    let mut dialled = accept_for(&peer, ELSEWHERE).await;
    dialled.send(&Message::Have(Have::default())).await;
    // The creating step of the document every device of these tests has, not the one dialled for.
    dialled.send(&Message::Steps(vec![creating_step()])).await;
    let closing = loop {
        if let Message::Closing(reason) = dialled.message().await {
            break reason;
        }
    };
    assert_eq!(closing, ClosingReason::Malformed);
    assert!(!b.holds(ELSEWHERE));
}

/// The first connection the device dials on `listener` for `document`, its hellos exchanged; those for other documents, and
/// place connections, are closed.
pub(crate) async fn accept_for(listener: &TcpListener, document: DocumentId) -> Scripted {
    loop {
        let (stream, _) = listener.accept().await.unwrap();
        let mut peer = Scripted::meet(stream, ConnectionEnd::Listener).await;
        if peer.hears_hello_for(document).await {
            peer.say_hello(document).await;
            return peer;
        }
    }
}

/// A device dials a place whenever it is not connected to it, so its place connection may come before the document's.
#[tokio::test]
async fn a_scripted_device_passes_over_a_place_connection_when_it_waits_for_a_documents() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let dials = async {
        let mut place = Scripted::meet(TcpStream::connect(address).await.unwrap(), ConnectionEnd::Dialler).await;
        let hello = DeviceHello {
            name: "Ben's laptop".to_owned(),
            port: 0,
        };
        place.send(&Message::DeviceHello(hello)).await;
        let mut dialled = Scripted::dial_as_known(address, ELSEWHERE).await;
        assert!(dialled.hears_hello_for(ELSEWHERE).await);
    };
    tokio::join!(accept_for(&listener, ELSEWHERE), dials);
}

/// Must not break: E18.13. The document comes from another device at the moment a person puts its file back: the file is taken,
/// nothing is made beside it, and what this device kept of the document stays.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_file_put_back_as_the_document_comes_is_the_one_taken() {
    let a = Device::start("a", &[], &[]).await;
    let (thesis, made) = a.create_called("Thesis").await;
    let b = Device::start("b", &[], &[a.address()]).await;
    a.sends(thesis, &b).await;
    drop(b.window_on(thesis).await);
    let data = b.stopped().await;
    let first = creating_step_of(thesis, &made);
    drop(a);
    let (file, away) = (
        data.path().join("Claudia").join("Thesis.claudia"),
        data.path().join("away"),
    );
    let kept = data
        .path()
        .join("documents")
        .join(thesis.to_string())
        .join("replica.toml");
    let replica = std::fs::read(&kept).unwrap();
    std::fs::rename(&file, &away).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let b = Device::start_again(data, &[]).await;
    let _place = ScriptedPlace::new(b.address(), listener.local_addr().unwrap().port(), thesis).await;
    let documents = b.documents();
    while !documents.here().contains(&thesis) {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    // A window waits for the document from the other device, and is asked to come again once the file is there.
    let window = async {
        loop {
            match crate::signed_in::window(documents, thesis).await {
                Err(claudia_server::Error::FileChanging) => {
                    documents.look_again().await.unwrap();
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                }
                answered => break answered,
            }
        }
    };
    let coming = async {
        let mut peer = accept_for(&listener, thesis).await;
        peer.send(&Message::Have(Have::default())).await;
        // Seen by no look yet as the creating step comes.
        std::fs::rename(&away, &file).unwrap();
        peer.send(&Message::Steps(vec![first])).await;
        peer
    };
    let (window, _peer) = tokio::join!(window, coming);
    drop(window.unwrap());
    let files = claudia_files(b.data());
    assert_eq!(
        files.iter().filter(|name| name.starts_with("Thesis")).count(),
        1,
        "{files:?}"
    );
    assert_eq!(std::fs::read(&kept).unwrap(), replica);
}

/// Must not break: E18.13. A file taken out and put back connects again at once: the dialler that was told that the document
/// is not here does not wait out its 30 s (D3164, D3225).
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_file_put_back_connects_again_at_once() {
    let a = Device::start("a", &[], &[]).await;
    let (thesis, _) = a.create_called("Thesis").await;
    let b = Device::start("b", &[], &[a.address()]).await;
    a.sends(thesis, &b).await;
    drop(b.window_on(thesis).await);
    let (file, away) = (b.data().join("Claudia").join("Thesis.claudia"), b.data().join("away"));
    std::fs::rename(&file, &away).unwrap();
    b.documents().look_again().await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    b.documents().look_again().await.unwrap();
    // Long enough for the dialler to dial again, and to be refused.
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    assert!(b.documents().connection(thesis).is_none());
    std::fs::rename(&away, &file).unwrap();
    b.documents().look_again().await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    b.documents().look_again().await.unwrap();
    let connected = async {
        while !b.window_on(thesis).await.welcome().connected {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), connected)
        .await
        .unwrap();
}

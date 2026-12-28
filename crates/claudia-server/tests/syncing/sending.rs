//! Sending a document to another device, whose person accepts (E18.14, D3212): what each side is told, what is on the disk
//! after it, and that the two stay places of each other.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::time::Duration;

use claudia_server::places::DeviceShown;

use crate::devices::{Author, Device, long_text};
use crate::steps::creating_step_of;

/// Completes once the pages of `device` show what `wanted` accepts.
async fn shows(device: &Device, wanted: impl Fn(&DeviceShown) -> bool) {
    let mut shown = device.places().shown();
    let told = shown.wait_for(|shown| wanted(shown));
    tokio::time::timeout(Duration::from_secs(60), told)
        .await
        .unwrap()
        .unwrap();
}

fn is_online(shown: &DeviceShown) -> bool {
    shown.places.iter().all(|place| place.state == "online") && !shown.places.is_empty()
}

/// Must not break: E18.14. The key risk of sending: Ana is told that Ben accepted, and he has no document, or not all of it.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_document_sent_and_accepted_is_there_with_its_history_when_ben_is_told() {
    let a = Device::start("a", &[], &[]).await;
    let (thesis, file) = a.create_called("Thesis").await;
    let written = Author::of(&creating_step_of(thesis, &file), 10).types(&long_text(), 4);
    a.types_into(thesis, &written).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    a.sends(thesis, &b).await;
    let arrived = |shown: &DeviceShown| {
        let id = Some(thesis.to_string());
        shown
            .received
            .iter()
            .any(|received| received.document == id && received.state == "arrived")
    };
    shows(&b, arrived).await;
    assert_eq!(b.main_of(thesis).await, a.main_of(thesis).await);
    assert!(b.data().join("Claudia").join("Thesis.claudia").exists());
    let accepted = |shown: &DeviceShown| shown.sent.iter().all(|sent| sent.state == "accepted");
    shows(&a, accepted).await;
}

/// Ben has it already, as from a USB stick: he is asked all the same, and no second file is made.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_document_that_is_there_already_arrives_at_once_and_stays_one_file() {
    let a = Device::start("a", &[], &[]).await;
    let (thesis, _) = a.create_called("Thesis").await;
    let b = Device::start("b", &[], &[a.address()]).await;
    let id = Some(thesis.to_string());
    for times in 1..=3 {
        a.sends(thesis, &b).await;
        shows(&b, |shown| {
            let arrived = shown.received.iter().filter(|received| received.document == id);
            arrived.count() == times
        })
        .await;
    }
    let files = std::fs::read_dir(b.data().join("Claudia")).unwrap();
    let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
    assert_eq!(names.filter(|name| name.starts_with("Thesis")).count(), 1);
}

/// Ben's disk has no room for it, here a folder where one of its files goes: he is told, and once there is room, the
/// document sent again comes, without a restart.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_document_that_could_not_be_kept_comes_when_it_is_sent_again() {
    let a = Device::start("a", &[], &[]).await;
    let (thesis, _) = a.create_called("Thesis").await;
    let b = Device::start("b", &[], &[a.address()]).await;
    let in_the_way = b
        .data()
        .join("documents")
        .join(thesis.to_string())
        .join("openings.toml");
    std::fs::create_dir_all(&in_the_way).unwrap();
    a.sends_in_vain(thesis, &b).await;
    std::fs::remove_dir(&in_the_way).unwrap();
    a.sends(thesis, &b).await;
    shows(&b, |shown| shown.received.iter().any(|offer| offer.state == "arrived")).await;
    assert_eq!(b.main_of(thesis).await, a.main_of(thesis).await);
}

/// Must not break: E18.14. The key risk of places: after a restart, the two don't find each other, and what one writes stays
/// where it is.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_two_places_find_each_other_after_both_were_started_again() {
    let a = Device::start("a", &[], &[]).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    shows(&a, is_online).await;
    shows(&b, is_online).await;
    let address = a.address();
    let (a, b) = (a.stopped().await, b.stopped().await);
    let listener = tokio::net::TcpListener::bind(address).await.unwrap();
    let a = Device::start_again_on(a, listener);
    let b = Device::start_again(b, &[]).await;
    let typed = Author::new(10).types("a", 3);
    a.types(&typed).await;
    b.has(&typed).await;
    shows(&b, is_online).await;
}

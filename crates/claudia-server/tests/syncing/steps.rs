//! Syncing steps between devices, headless (Taiga #1059): two and three devices in one process, connected over real
//! sockets on 127.0.0.1, converge, online and after one was disconnected; one that rejoins gets exactly what it
//! lacks (D3160–D3164); presence and previews between them (Taiga #1061); and a document one device has reaching
//! the others as first replicas (Taiga #1062).

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use crate::devices::scripted::Scripted;
use crate::devices::{Author, Device, creating_step, creating_step_of, document, long_text};
use claudia_core::replication::{Dot, VersionVector};
use claudia_core::storage::SealedStep;
use claudia_server::connection::wire::{ClosingReason, Message};
use claudia_server::host::Have;
use claudia_server::program::DocumentId;

/// Completes once every one of `devices` has every one of `steps`, and checks that their mains are the same.
pub(crate) async fn agree(devices: &[&Device], steps: &[SealedStep]) {
    for device in devices {
        device.has(steps).await;
    }
    let first = devices[0].main().await;
    for device in &devices[1..] {
        assert_eq!(device.main().await, first);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn two_devices_that_each_wrote_offline_get_what_they_lack_when_they_connect() {
    let (mut ana, mut ben) = (Author::new(), Author::new());
    let (anas, bens) = (ana.types("a", 3), ben.types(&long_text(), 4));
    let a = Device::start("a", &anas, &[]).await;
    let b = Device::start("b", &bens, &[a.address()]).await;
    agree(&[&a, &b], &[anas, bens].concat()).await;
}

/// Must not break: E18.9. The key risk of syncing steps: what one device types reaches the others while they are
/// connected, passed on by a device that did not write it when they are not connected to each other (P2P design,
/// decision 7).
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_step_typed_on_one_device_reaches_every_device_of_a_chain_of_three() {
    let (mut ana, mut cleo) = (Author::new(), Author::new());
    let a = Device::start("a", &[], &[]).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    let c = Device::start("c", &[], &[b.address()]).await;
    agree(&[&a, &b, &c], &[creating_step()]).await;
    let typed_on_a = ana.types("a", 2);
    a.types(&typed_on_a).await;
    agree(&[&a, &b, &c], &typed_on_a).await;
    let typed_on_c = cleo.types("c", 2);
    c.types(&typed_on_c).await;
    agree(&[&a, &b, &c], &[typed_on_a, typed_on_c].concat()).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn three_devices_that_each_dial_the_others_converge() {
    let (mut ana, mut ben, mut cleo) = (Author::new(), Author::new(), Author::new());
    let offline = [ana.types("a", 2), ben.types("b", 2), cleo.types("c", 2)];
    let a = Device::start("a", &offline[0], &[]).await;
    let b = Device::start("b", &offline[1], &[a.address()]).await;
    let c = Device::start("c", &offline[2], &[a.address(), b.address()]).await;
    let online = [ana.types("a", 1), ben.types("b", 1), cleo.types("c", 1)];
    a.types(&online[0]).await;
    b.types(&online[1]).await;
    c.types(&online[2]).await;
    agree(&[&a, &b, &c], &[offline.concat(), online.concat()].concat()).await;
}

/// D3161: two devices that each dial the other meet twice, keep the same one of the two connections, and converge.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn two_devices_that_dial_each_other_keep_one_connection_and_converge() {
    let (to_a, to_b) = (listener().await, listener().await);
    let (a_address, b_address) = (to_a.local_addr().unwrap(), to_b.local_addr().unwrap());
    let (mut ana, mut ben) = (Author::new(), Author::new());
    let offline = [ana.types("a", 2), ben.types("b", 2)];
    let a = Device::start_on("a", &offline[0], to_a, &[b_address]);
    let b = Device::start_on("b", &offline[1], to_b, &[a_address]);
    for device in [&a, &b] {
        let mut counts = device.counts();
        let met_twice = counts.wait_for(|counts| counts.met >= 2);
        tokio::time::timeout(std::time::Duration::from_secs(20), met_twice)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(counts.borrow().kept, 1);
    }
    let online = [ana.types("a", 1), ben.types("b", 1)];
    a.types(&online[0]).await;
    b.types(&online[1]).await;
    agree(&[&a, &b], &[offline.concat(), online.concat()].concat()).await;
}

pub(crate) async fn listener() -> tokio::net::TcpListener {
    tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_device_that_was_disconnected_catches_up_and_the_others_get_what_it_wrote_apart() {
    let (mut ana, mut ben, mut cleo) = (Author::new(), Author::new(), Author::new());
    let a = Device::start("a", &[], &[]).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    let mut c = Device::start("c", &[], &[b.address()]).await;
    let before = cleo.types("c", 1);
    c.types(&before).await;
    agree(&[&a, &b, &c], &before).await;
    c.disconnect();
    let while_apart = [ana.types(&long_text(), 2), ben.types(&long_text(), 2)];
    a.types(&while_apart[0]).await;
    b.types(&while_apart[1]).await;
    agree(&[&a, &b], &while_apart.concat()).await;
    let written_apart = cleo.types("c", 3);
    c.types(&written_apart).await;
    c.connect(&[b.address()]).await;
    agree(&[&a, &b, &c], &[before, while_apart.concat(), written_apart].concat()).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_device_that_stopped_and_started_again_catches_up() {
    let (mut ana, mut ben) = (Author::new(), Author::new());
    let offline = ana.types("a", 2);
    let a = Device::start("a", &offline, &[]).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    let first = ana.types("a", 1);
    a.types(&first).await;
    b.stop().await;
    let later = ana.types("a", 2);
    a.types(&later).await;
    let bens = ben.types("b", 1);
    let b = Device::start("b-again", &bens, &[a.address()]).await;
    agree(&[&a, &b], &[offline, first, later, bens].concat()).await;
}

fn ids(steps: &[SealedStep]) -> Vec<Dot> {
    steps.iter().map(|step| step.id).collect()
}

/// What a replica that has `steps` and the creating step has.
pub(crate) fn have_of(steps: &[SealedStep]) -> VersionVector {
    let mut reader = Author::new();
    reader.receives(steps);
    reader.version_vector().clone()
}

/// Must not break: E18.9. The key risk of rejoining: a device that comes back gets exactly the steps it lacks, over a
/// real socket, in the order stored, after the presence known, and then caught up (D3162).
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_device_that_rejoins_gets_exactly_what_it_lacks() {
    let (mut ana, mut ben) = (Author::new(), Author::new());
    let anas = ana.types("a", 4);
    let bens = ben.types("b", 3);
    let a = Device::start("a", &[anas.clone(), bens.clone()].concat(), &[]).await;
    let _window = a.window().await;
    let mut rejoining = Scripted::dial(a.address(), document()).await;
    assert!(rejoining.hears_hello_for(document()).await);
    rejoining.people_have().await;
    assert!(matches!(rejoining.message().await, Message::Have(_)));
    let had = [&anas[..2], &bens[..]].concat();
    rejoining
        .send(&Message::Have(Have {
            steps: have_of(&had),
            locks: VersionVector::default(),
        }))
        .await;
    // The presence of who is signed in goes before catch-up (D3162).
    assert!(matches!(rejoining.message().await, Message::Presence { .. }));
    let Message::Steps(lacked) = rejoining.message().await else {
        panic!("the steps it lacks");
    };
    assert_eq!(ids(&lacked), ids(&anas[2..]));
    assert_eq!(rejoining.message().await, Message::CaughtUp);
}

/// Must not break: E18.9. The key risk of keeping before delivering: a step that comes before one it follows is lost on its way, or
/// closes the connection. Ben's follows Ana's, and comes first: it is kept, passed on, and shown once hers is there (D3265).
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_step_that_comes_before_one_it_follows_is_kept_and_reaches_every_device() {
    let (mut ana, mut ben) = (Author::new(), Author::new());
    let anas = ana.types("a", 1);
    ben.receives(&anas);
    let bens = ben.types("b", 1);
    let a = Device::start("a", &[], &[]).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    let mut other = Scripted::dial(a.address(), document()).await;
    assert!(other.hears_hello_for(document()).await);
    other.send(&Message::Steps(bens.clone())).await;
    // What it has is said after what came is taken in: the step is among it, though its text is nowhere yet.
    let kept = async {
        loop {
            if let Message::Have(have) = other.message().await
                && have.steps.contains(bens[0].id)
            {
                return;
            }
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(20), kept)
        .await
        .unwrap();
    assert!(!a.window().await.version_vector().contains(bens[0].id));
    other.send(&Message::Steps(anas.clone())).await;
    agree(&[&a, &b], &[anas, bens].concat()).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_device_asked_for_a_document_it_does_not_have_closes_not_here() {
    let a = Device::start("a", &[], &[]).await;
    let elsewhere = DocumentId::of_creating_step(Dot {
        opening: claudia_core::replication::OpeningId::from_random(2),
        counter: 1,
    });
    // A place, once its own document was accepted.
    drop(Scripted::dial(a.address(), document()).await);
    let mut place = Scripted::dial_as_known(a.address(), elsewhere).await;
    assert_eq!(place.message().await, Message::Closing(ClosingReason::NotHere));
}

/// Must not break: E18.9. The key risk of diallers for documents opened while the program runs: a document created on
/// a running device reaches the devices it dials without a restart (Taiga #1132). The other device holds a copy of the
/// new document's file, as receiving a first replica is Taiga #1062, and has no dialler of its own for it.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_document_created_while_the_program_runs_reaches_the_devices_it_dials() {
    let a = Device::start("a", &[], &[]).await;
    let (created, file) = a.create().await;
    let creating = creating_step_of(created, &file);
    let b = Device::start_holding("b", &[], &[(created, file)], listener().await, &[]);
    a.dials(b.address());
    let typed = Author::of(&creating).types("a", 3);
    a.types_into(created, &typed).await;
    b.has_in(created, &typed).await;
}

/// Changes the byte at `at` of what the line `number` of `file` holds, and makes its CRC right again, as somebody does who knows the format.
fn change_line(file: &std::path::Path, number: usize, at: usize) {
    let text = std::fs::read_to_string(file).unwrap();
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let line = &mut lines[number];
    let content = line.find("\"b\":\"").unwrap() + 5 + at;
    let other = if line.as_bytes()[content] == b'A' { "B" } else { "A" };
    line.replace_range(content..=content, other);
    let end = line.rfind(",\"crc\"").unwrap();
    let crc = crc32c(&line.as_bytes()[..end]);
    line.replace_range(end.., &format!(",\"crc\":\"{crc:08x}\"}}"));
    std::fs::write(file, lines.join("\n") + "\n").unwrap();
}

fn crc32c(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |crc, _| {
            crc >> 1 ^ if crc & 1 == 1 { 0x82f6_3b78 } else { 0 }
        })
    })
}

/// Must not break: E18.9. The key risk of a changed file: Ana is shown words nobody wrote, or her document stays behind for good. It shows
/// what is still sound, a copy of the file is kept, and the rest comes from Ben.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_file_somebody_changed_shows_only_what_is_sound_and_gets_the_rest_again() {
    let written = Author::new().types("a", 5);
    let b = Device::start("b", &written, &[]).await;
    // The kinds of lines: the creating step and those written, and the records of who opened the document.
    for kind in ["step", "opening"] {
        let a = Device::start(&format!("a-{kind}"), &written, &[]).await;
        let (file, before) = (a.file(), a.main().await);
        let data = a.stopped().await;
        let text = std::fs::read_to_string(&file).unwrap();
        let of_kind = |line: &&str| line.starts_with(&format!("{{\"t\":\"{kind}\""));
        let last_but_one = text.lines().filter(of_kind).count() - 2;
        let changed = text.lines().enumerate().filter(|(_, line)| of_kind(line));
        change_line(&file, changed.map(|(number, _)| number).nth(last_but_one).unwrap(), 90);
        let as_changed = std::fs::read(&file).unwrap();

        let a = Device::start_again(data, &[]).await;
        let opened = crate::signed_in::window(a.documents(), document()).await;
        let aside = file.with_file_name(format!("{}.claudia.damaged", document()));
        assert_eq!(std::fs::read(aside).unwrap(), as_changed);
        // Without its first step it can't be opened yet, which isn't Ana's password's fault.
        assert_eq!(opened.is_ok(), kind == "step");
        assert!(!matches!(opened, Err(claudia_server::Error::WrongNameOrPassword)));
        if opened.is_ok() {
            assert_ne!(a.main().await, before);
        }
        drop(opened);
        a.dials(b.address());
        a.keeps(&[&[creating_step()], &written[..]].concat()).await;
        a.has(&written).await;
        assert_eq!(a.main().await, before, "{kind}");
        // It stays so.
        let a = Device::start_again(a.stopped().await, &[]).await;
        assert_eq!(a.main().await, before, "{kind}");
    }
}

/// Must not break: E18.9. The same of what the file says of the people and their keys: other devices were told that it is there, and would never send it
/// again, so that Ana's password opened her document no more.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_what_somebody_changed_of_the_people_comes_again_from_another_device() {
    let b = Device::start("b", &[], &[]).await;
    for kind in ["epoch-keys", "people", "key-slot"] {
        let a = Device::start(&format!("a-{kind}"), &[], &[]).await;
        let file = a.file();
        let data = a.stopped().await;
        let text = std::fs::read_to_string(&file).unwrap();
        let of_kind = |line: &str| line.starts_with(&format!("{{\"t\":\"{kind}\""));
        let lines: Vec<usize> = (text.lines().enumerate())
            .filter(|(_, line)| of_kind(line))
            .map(|(number, _)| number)
            .collect();
        // The keys, the first record, and every slot, as Ana's may be any of them.
        let changed = if kind == "key-slot" { &lines[..] } else { &lines[..1] };
        for &number in changed {
            change_line(&file, number, 120);
        }
        let a = Device::start_again(data, &[]).await;
        assert!(
            crate::signed_in::window(a.documents(), document()).await.is_err(),
            "{kind}"
        );
        a.dials(b.address());
        let opens = async {
            while crate::signed_in::window(a.documents(), document()).await.is_err() {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        };
        let within = std::time::Duration::from_secs(20);
        assert!(tokio::time::timeout(within, opens).await.is_ok(), "{kind}");
    }
}

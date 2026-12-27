//! Syncing locks between devices, headless (Taiga #1060): a part held on one device is refused on the other; a step
//! made without the claim waits on both and shows on both at the release; a lost lock across devices; and the
//! acknowledgements, passed on and kept, with nothing pruned (P2P design decision 25, D3162, Q9 of the design
//! skeleton).

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::time::Duration;

use claudia_core::replication::{Dot, VersionVector};
use claudia_core::storage::SealedStep;
use claudia_server::connection::wire::Message;
use claudia_server::host::{
    AttachedWindow, EditRefusal, Have, Holder, MainFingerprint, RequestToken, TextEdit, WindowCharId, WindowEvent,
};

use crate::devices::scripted::Scripted;
use crate::devices::{Author, DOCUMENT, Device};

/// How long a test waits for devices to agree before it fails, so that a broken build fails rather than hangs.
const WITHIN: Duration = Duration::from_secs(20);

/// The text both devices start with: twelve words, so that a claim at its end leaves its first words free.
const WORDS: &str = "one two three four five six seven eight nine ten eleven twelve";

/// The text written by Ana on no device, and the dot of its last character.
fn written() -> (Vec<SealedStep>, Dot) {
    let words = Author::new(10).types(WORDS, 1);
    let first = words[0].id;
    let length = u64::try_from(WORDS.chars().count()).unwrap();
    let last = Dot {
        counter: first.counter + length - 1,
        ..first
    };
    (words, last)
}

/// `text` typed by `window` after the character `after`.
async fn type_after(window: &AttachedWindow, after: Dot, text: &str) -> Result<(), EditRefusal> {
    let edit = TextEdit {
        after: Some(WindowCharId::Real(after)),
        remove: None,
        text: text.to_owned(),
    };
    window
        .replace_text(RequestToken("1".to_owned()), edit)
        .await
        .map(|_| ())
}

/// Completes once `device` has taken in every lock entry `from` made before: what `from` sends to a connection goes in the
/// order made, so once it has a step made after them, it has them too. A new connection sends the lock entries after the
/// steps it catches up with, so a second step follows the first. As each of the two dials the other (D3212), one
/// connection can take the place of another between the two steps; then it is done again.
/// Returns how many steps it made.
async fn passed_on(from: &Device, device: &Device, marker: &mut Author) -> usize {
    let mut made = 0;
    loop {
        let ended = || [from, device].map(|device| device.counts().borrow().ended);
        let before = ended();
        for _ in 0..2 {
            let step = marker.types("x", 1);
            from.types(&step).await;
            device.has(&step).await;
            made += 1;
        }
        if ended() == before {
            return made;
        }
    }
}

/// A third device, connected to `device`, which is then not apart while the one it is tested with starts again: apart, it would
/// let go of the words it holds after a second (D3120), and a start takes longer than that on a slow disk.
async fn company_of(device: &Device, words: &[SealedStep], marker: &mut Author) -> Device {
    let company = Device::start("company", words, &[device.address()]).await;
    passed_on(device, &company, marker).await;
    company
}

/// The text of the mains of `a` and `b`, once they are the same and the text holds every one of `shown`.
async fn settled(a: &Device, b: &Device, shown: &[&str]) -> String {
    let waiting = async {
        loop {
            let (main, other) = (a.main().await, b.main().await);
            if main == other && shown.iter().all(|words| text(&main).contains(words)) {
                return text(&main);
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(WITHIN, waiting).await.unwrap()
}

/// Completes once `device`'s main has `step` pending, hidden until its claim is released.
async fn pending_on(device: &Device, step: Dot) {
    let waiting = async {
        while !device.main().await.pending.contains(&step) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(WITHIN, waiting).await.unwrap();
}

/// The next event of `window` that `wanted` picks.
async fn told(window: &mut AttachedWindow, wanted: impl Fn(&WindowEvent) -> bool) -> WindowEvent {
    let waiting = async {
        loop {
            let event = window.next_event().await.unwrap();
            if wanted(&event) {
                return event;
            }
        }
    };
    tokio::time::timeout(WITHIN, waiting).await.unwrap()
}

/// The text of `main`, paragraph breaks left out.
fn text(main: &MainFingerprint) -> String {
    main.texts[0]
        .text
        .replace(claudia_core::replication::PARAGRAPH_BREAK, "")
}

/// Must not break: E18.10. The key risk of syncing locks: what one device holds, the other refuses, until the release
/// reaches it (P2P design decision 25).
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_part_held_on_one_device_is_refused_on_the_other_until_the_release() {
    let (words, end) = written();
    let mut marker = Author::new(40);
    let a = Device::start("a", &words, &[]).await;
    let b = Device::start("b", &words, &[a.address()]).await;
    passed_on(&a, &b, &mut marker).await;
    let anas = a.window().await;
    type_after(&anas, end, " red").await.unwrap();
    passed_on(&a, &b, &mut marker).await;
    let bens = b.window().await;
    let refused = type_after(&bens, end, "!").await;
    assert!(
        matches!(
            refused,
            Err(EditRefusal::Locked {
                holder: Holder::Person { .. }
            })
        ),
        "{refused:?}"
    );
    drop(anas);
    let after_release = async {
        while type_after(&bens, end, "!").await.is_err() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(WITHIN, after_release).await.unwrap();
    drop(bens);
    settled(&a, &b, &["!", " red"]).await;
}

/// The late claim (D3012): a step made without having seen the claim waits on both devices, and both show it at the
/// release; the claimant's windows are told it waited (the design skeleton's §2.5).
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_step_made_without_the_claim_waits_on_both_devices_and_shows_on_both_at_the_release() {
    let (words, end) = written();
    let mut marker = Author::new(40);
    let a = Device::start("a", &words, &[]).await;
    let b = Device::start("b", &words, &[a.address()]).await;
    passed_on(&a, &b, &mut marker).await;
    let (anas, mut anas_other) = (a.window().await, a.window().await);
    type_after(&anas, end, " red").await.unwrap();
    passed_on(&a, &b, &mut marker).await;
    let mut carl = Author::new(30);
    carl.receives(&words);
    let late = carl.types_after(end, " old");
    b.types(std::slice::from_ref(&late)).await;
    pending_on(&b, late.id).await;
    pending_on(&a, late.id).await;
    assert!(!text(&a.main().await).contains("old"), "hidden until the release");
    drop(anas);
    let waited = told(&mut anas_other, |event| {
        matches!(event, WindowEvent::OtherWaited { .. })
    })
    .await;
    assert_eq!(
        waited,
        WindowEvent::OtherWaited {
            step: late.id,
            author_name: None
        }
    );
    settled(&a, &b, &[" old", " red"]).await;
}

/// A lost lock across devices (D3062): two devices apart claim the same words; when they meet, the smaller stamp wins,
/// the loser's session ends at once and its result waits, and at the winner's release both show both results and the
/// winner's other window is told the loser's waited.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_claim_that_lost_to_another_devices_waits_for_its_release_on_both() {
    let (words, end) = written();
    let a = Device::start("a", &words, &[]).await;
    let mut b = Device::start("b", &words, &[]).await;
    let (anas, anas_other) = (a.window().await, a.window().await);
    let (bens, bens_other) = (b.window().await, b.window().await);
    type_after(&anas, end, " red").await.unwrap();
    type_after(&bens, end, " old").await.unwrap();
    let (mut anas, mut bens) = (anas, bens);
    b.connect(&[a.address()]).await;
    let is_waiting = |event: &WindowEvent| matches!(event, WindowEvent::Waiting { .. });
    let (lost, mut winners_other) = tokio::select! {
        event = told(&mut anas, is_waiting) => (event, bens_other),
        event = told(&mut bens, is_waiting) => (event, anas_other),
    };
    let WindowEvent::Waiting { step } = lost else {
        panic!("waiting");
    };
    drop((anas, bens));
    let waited = told(&mut winners_other, |event| {
        matches!(event, WindowEvent::OtherWaited { .. })
    })
    .await;
    assert_eq!(
        waited,
        WindowEvent::OtherWaited {
            step,
            author_name: None
        }
    );
    settled(&a, &b, &[" old", " red"]).await;
}

/// Crash recovery's release reaches the other device (Taiga #1045, its comment of 2026-12-19): a device killed during
/// a lock session starts again, ends the saved session as its result and releases its claim, and the other device
/// shows the result and takes typing in the words that were held.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn the_release_of_a_device_that_recovers_from_a_kill_reaches_the_other() {
    let (words, end) = written();
    let mut marker = Author::new(40);
    let mut a = Device::start("a", &words, &[]).await;
    let b = Device::start("b", &words, &[a.address()]).await;
    passed_on(&a, &b, &mut marker).await;
    let anas = a.window().await;
    type_after(&anas, end, " red").await.unwrap();
    passed_on(&a, &b, &mut marker).await;
    let bens = b.window().await;
    assert!(type_after(&bens, end, "!").await.is_err(), "held");
    let _company = company_of(&b, &words, &mut marker).await;
    let killed = a.killed_copy("a-killed");
    a.disconnect();
    drop(anas);
    a.stop().await;
    let a = Device::start_again(killed, &[b.address()]).await;
    // What was left waits until she signs in (D3188).
    let _window = a.window().await;
    let after_recovery = async {
        while type_after(&bens, end, "!").await.is_err() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(WITHIN, after_recovery).await.unwrap();
    drop(bens);
    settled(&a, &b, &[" red", "!"]).await;
}

/// Must not break: E18.14. Ana types on her desktop, and on her laptop, killed as she typed there, she signs in again: one
/// user, two devices. The laptop lets go of what it held itself, and not of the words she holds on the desktop.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_signing_in_on_one_device_lets_go_of_nothing_held_on_the_other() {
    let (words, end) = written();
    let mut marker = Author::new(40);
    let mut laptop = Device::start("laptop", &words, &[]).await;
    let desktop = Device::start("desktop", &words, &[laptop.address()]).await;
    passed_on(&laptop, &desktop, &mut marker).await;
    let on_desktop = desktop.window().await;
    type_after(&on_desktop, end, " red").await.unwrap();
    passed_on(&desktop, &laptop, &mut marker).await;
    let _company = company_of(&desktop, &words, &mut marker).await;
    let killed = laptop.killed_copy("laptop-killed");
    laptop.disconnect();
    laptop.stop().await;
    let laptop = Device::start_again(killed, &[desktop.address()]).await;
    let on_laptop = laptop.window().await;
    passed_on(&laptop, &desktop, &mut marker).await;
    assert!(type_after(&on_laptop, end, "!").await.is_err(), "held on the desktop");
    drop(on_desktop);
    settled(&laptop, &desktop, &[" red"]).await;
}

/// Acknowledgements are passed on as they came and kept, and the cut prunes nothing (D3162, Q9 of the design
/// skeleton): a device that joins later gets every step, both lock entries and the acknowledgement of each device.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn acknowledgements_are_passed_on_and_kept_and_nothing_is_pruned() {
    let (words, end) = written();
    let mut marker = Author::new(40);
    let a = Device::start("a", &words, &[]).await;
    let b = Device::start("b", &words, &[a.address()]).await;
    let markers = passed_on(&a, &b, &mut marker).await;
    let anas = a.window().await;
    type_after(&anas, end, " red").await.unwrap();
    drop(anas);
    let joining = async {
        loop {
            let (steps, locks, acknowledgements) = catch_up(&a).await;
            if acknowledgements.len() == 2 {
                return (steps, locks, acknowledgements);
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let (steps, locks, acknowledgements) = tokio::time::timeout(WITHIN, joining).await.unwrap();
    assert!(steps.contains(&words[0].id), "nothing is pruned: {steps:?}");
    assert_eq!(
        steps.len(),
        markers + 2,
        "the words, the markers and Ana's result: {steps:?}"
    );
    assert_eq!(locks, 2, "the claim and its release");
    assert_ne!(
        acknowledgements[0], acknowledgements[1],
        "one of each device: the other's passed on as it came"
    );
}

/// What a device that has only the creating step gets from `device` as it catches up: the ids of the steps, how many
/// lock entries, and the replica of each acknowledgement.
async fn catch_up(device: &Device) -> (Vec<Dot>, usize, Vec<[u8; 8]>) {
    let mut joining = Scripted::dial(device.address(), DOCUMENT).await;
    assert!(joining.hears_hello_for(DOCUMENT).await);
    joining.people_have().await;
    assert!(matches!(joining.message().await, Message::Have(_)));
    let have = Have {
        steps: crate::steps::have_of(&[]),
        locks: VersionVector::default(),
    };
    joining.send(&Message::Have(have)).await;
    let (mut steps, mut locks, mut acknowledgements) = (Vec::new(), 0, Vec::new());
    loop {
        match joining.message().await {
            Message::Steps(part) => steps.extend(part.iter().map(|step| step.id)),
            Message::Locks(entries) => locks += entries.entries.len(),
            Message::Acknowledgement(acknowledgement) => acknowledgements.push(acknowledgement.replica),
            Message::CaughtUp => return (steps, locks, acknowledgements),
            // The device's presence and previews may come at any time.
            Message::Presence { .. } | Message::Preview { .. } => {}
            other => panic!("not of a catch-up: {other:?}"),
        }
    }
}

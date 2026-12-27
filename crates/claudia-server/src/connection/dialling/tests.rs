use std::path::PathBuf;

use claudia_core::replication::{AllowAll, AuthorId, Dot, OpeningId, Primitives, Replica};

use claudia_document_file::JsonLinesStore;

use super::*;
use crate::program::{DataFolder, DocumentId};

/// The document of the tests, named by the dot of its creating step.
const LETTER: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x4d),
    counter: 1,
});

fn letter() -> Dot {
    Dot {
        opening: claudia_core::replication::OpeningId::from_random(0x4d),
        counter: 1,
    }
}

/// A place that is never there.
const NOBODY: DeviceId = DeviceId([0; 32]);

/// A data folder of its own with the document [`LETTER`], deleted when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir()
            .join("claudia-server-tests")
            .join(format!("{}-dialling-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let store = crate::claudia_file::open(&path, &LETTER.to_string()).unwrap();
        let mut maker = Replica::open(letter().opening, store, &AllowAll).unwrap();
        maker.create(AuthorId(7), 0, Primitives::default(), &AllowAll).unwrap();
        Self(path)
    }

    fn documents(&self) -> Arc<Documents> {
        Arc::new(Documents::new(DataFolder::lock(&self.0).unwrap()))
    }

    /// The device that has the document, and knows no other.
    fn device(&self) -> Arc<ThisEnd<JsonLinesStore>> {
        ThisEnd::knowing(self.documents(), NOBODY, None)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_dialler_dials_again_at_once_after_a_connection_that_broke_or_was_dropped_or_stopped() {
    for ended in [
        Ended::Broken,
        Ended::Dropped,
        Ended::Closed(ClosingReason::Quiet),
        Ended::ClosedByOther(ClosingReason::Stopping),
        Ended::ClosedByOther(ClosingReason::Twice),
        Ended::ClosedByOther(ClosingReason::Unknown(77)),
    ] {
        assert_eq!(wait_after(ended, 0), Duration::ZERO, "{ended:?}");
        assert_eq!(wait_after(ended, u64::MAX), DIAL_AT_ONCE_WITHIN, "{ended:?}");
    }
}

#[test]
fn a_dialler_waits_30_seconds_after_a_closing_that_will_not_change_soon() {
    for reason in [
        ClosingReason::Limit,
        ClosingReason::Malformed,
        ClosingReason::NotHere,
        ClosingReason::StepFormat,
        ClosingReason::Version,
        ClosingReason::NoPlace,
        ClosingReason::ReachedItself,
    ] {
        assert_eq!(wait_after(Ended::Closed(reason), 0), WAIT_AFTER_REFUSAL);
        assert_eq!(wait_after(Ended::ClosedByOther(reason), 0), WAIT_AFTER_REFUSAL);
    }
}

#[test]
fn after_a_failed_attempt_a_dialler_waits_a_second_a_quarter_either_way() {
    assert_eq!(again(0), Duration::from_millis(750));
    assert_eq!(again(u64::MAX / 2), Duration::from_secs(1));
    assert_eq!(again(u64::MAX), Duration::from_millis(1250));
}

/// Two devices that listen, and are places of each other.
async fn two_places(
    test: &str,
) -> (
    [Scratch; 2],
    [Arc<ThisEnd<JsonLinesStore>>; 2],
    [String; 2],
    JoinSet<()>,
) {
    let scratches = [
        Scratch::new(&format!("{test}-one")),
        Scratch::new(&format!("{test}-other")),
    ];
    let devices = scratches.each_ref().map(Scratch::device);
    let mut listening = JoinSet::new();
    let mut addresses = [String::new(), String::new()];
    for (device, address) in devices.iter().zip(&mut addresses) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        *address = listener.local_addr().unwrap().to_string();
        listening.spawn(listen(Arc::clone(device), listener, ListenerCaps::default()));
    }
    for (here, there) in [(0, 1), (1, 0)] {
        let its = devices[there].places.this_device().id;
        devices[here].places.know(its, Some(&addresses[there]));
    }
    (scratches, devices, addresses, listening)
}

/// D3164: a dialler whose connection closed "twice" dials again only once a kept connection ended, and then at once.
/// The dialler is the device with the larger program run id, and it keeps a connection the other dialled: that one
/// wins by D3161's rule, so the dialler's own closes "twice".
#[tokio::test]
async fn a_dialler_whose_connection_closed_twice_dials_again_once_a_kept_one_ended() {
    let (_scratches, devices, _, _listening) = two_places("twice").await;
    let runs = devices
        .each_ref()
        .map(|device| device.documents.program_run_id(LETTER).unwrap().to_bytes());
    let (dialler, listener_end) = if runs[0] > runs[1] { (0, 1) } else { (1, 0) };
    let its = devices[listener_end].places.this_device().id;
    let this = Arc::clone(&devices[dialler]);
    let mut counts = this.kept.counts();
    let kept = this
        .kept
        .keep(LETTER.creating_step(), runs[dialler], runs[listener_end], false);
    let dialled_by_the_other = kept.unwrap();
    let serving = tokio::spawn({
        let this = Arc::clone(&this);
        async move { tokio::join!(dial_place(&this, its), dial_document(&this, its, LETTER)) }
    });
    let refused = counts.wait_for(|counts| counts.met >= 2);
    timeout(Duration::from_secs(10), refused).await.unwrap().unwrap();
    assert_eq!(counts.borrow().kept, 1);
    drop(dialled_by_the_other);
    let dialled_again = counts.wait_for(|counts| counts.met >= 3 && counts.kept == 1);
    timeout(Duration::from_secs(10), dialled_again).await.unwrap().unwrap();
    serving.abort();
}

/// Both know each other, and both dial: one place connection stays, and the document they share is found and connected.
#[tokio::test]
async fn two_places_find_each_other_and_the_document_both_have() {
    let (_scratches, devices, _, mut tasks) = two_places("find").await;
    for device in &devices {
        tasks.spawn(dial_all(Arc::clone(device)));
    }
    for device in &devices {
        let mut counts = device.kept.counts();
        let connected = counts.wait_for(|counts| counts.kept == 1);
        timeout(Duration::from_secs(10), connected).await.unwrap().unwrap();
        let mut shown = device.places.shown();
        let online = shown.wait_for(|shown| shown.places.iter().any(|place| place.state == "online"));
        timeout(Duration::from_secs(10), online).await.unwrap().unwrap();
    }
}

/// An offer to an address where nobody listens is given up at once; the person can try again.
#[tokio::test]
async fn an_offer_to_an_address_where_no_claudia_is_ends_not_reached() {
    let scratch = Scratch::new("nobody");
    let this = scratch.device();
    let nobody = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = DeviceAddress::typed(&nobody.local_addr().unwrap().to_string()).unwrap();
    drop(nobody);
    let file = crate::places::OfferedFile {
        name: "Thesis".into(),
        app: crate::connection::wire::OfferedApp::Composes,
        size: 1,
    };
    let to = crate::places::SendTo::Address(address);
    let offer = this.places.send(LETTER, &file, &to).unwrap().unwrap();
    timeout(Duration::from_secs(10), dial_for_offer(&this, offer))
        .await
        .unwrap();
    assert_eq!(this.places.shown().borrow().sent[0].state, "not_reached");
}

/// Ben's device has as many questions as it takes: Ana is told at once, instead of waiting for an answer nobody can give.
#[tokio::test]
async fn an_offer_the_other_device_refuses_ends_busy() {
    use crate::connection::wire::{Message, encode, preamble};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let scratch = Scratch::new("busy");
    let this = scratch.device();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = DeviceAddress::typed(&listener.local_addr().unwrap().to_string()).unwrap();
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let hello = crate::connection::wire::DeviceHello {
                device: DeviceId([5; 32]),
                name: "Ben's laptop".into(),
                port: 0,
            };
            let mut said = preamble(&[7; 32]);
            said.extend(encode(&Message::DeviceHello(hello)));
            said.extend(encode(&Message::Closing(ClosingReason::Limit)));
            stream.write_all(&said).await.unwrap();
            let _ = stream.read_to_end(&mut Vec::new()).await;
        }
    });
    let file = crate::places::OfferedFile {
        name: "Thesis".into(),
        app: crate::connection::wire::OfferedApp::Composes,
        size: 1,
    };
    let to = crate::places::SendTo::Address(address);
    let offer = this.places.send(LETTER, &file, &to).unwrap().unwrap();
    timeout(Duration::from_secs(10), dial_for_offer(&this, offer))
        .await
        .unwrap();
    let shown = this.places.shown().borrow().sent[0].clone();
    assert_eq!((shown.state, shown.to.as_str()), ("busy", "Ben's laptop"));
}

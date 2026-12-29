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
    use crate::connection::testing::{PlayedEnd, device_key};
    use crate::connection::wire::{ConnectionEnd, Message, encode};
    use tokio::io::AsyncWriteExt;
    let scratch = Scratch::new("busy");
    let this = scratch.device();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = DeviceAddress::typed(&listener.local_addr().unwrap().to_string()).unwrap();
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let mut ben = PlayedEnd::meet(stream, ConnectionEnd::Listener, &device_key(5)).await;
            let hello = crate::connection::wire::DeviceHello {
                name: "Ben's laptop".into(),
                port: 0,
            };
            let mut said = encode(&Message::DeviceHello(hello));
            said.extend(encode(&Message::Closing(ClosingReason::Limit)));
            ben.writer.write_all(&said).await.unwrap();
            ben.writer.flush().await.unwrap();
            while ben.incoming.next().await.is_ok() {}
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

/// Must not break: E18.9. The key risk of dialling a place: a device at the address of Ben's laptop says that it is Ben's laptop,
/// without its key, and is told which documents Ana has.
#[tokio::test]
async fn must_not_break_who_says_it_is_bens_laptop_without_its_key_is_told_nothing_and_shown() {
    use crate::connection::testing::device_key;
    let scratch = Scratch::new("pretending");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let ben = device_key(5).id();
    let this = ThisEnd::knowing(scratch.documents(), ben, Some(&address));
    let mallory = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        claudia_encrypt::listen_pretending(stream, &device_key(6), &device_key(5)).await
    });
    let mut shown = this.places.shown();
    let dialling = tokio::spawn({
        let this = Arc::clone(&this);
        async move { dial_place(&this, ben).await }
    });
    let different = shown.wait_for(|shown| shown.places[0].state == "other_device");
    let place = timeout(Duration::from_secs(10), different)
        .await
        .unwrap()
        .unwrap()
        .places[0]
        .clone();
    assert_eq!(place.other.unwrap().name, "127.0.0.1");
    assert!(mallory.await.unwrap().is_err(), "nothing was ever said to it");
    dialling.abort();
}

/// An older claudia at a place's address is dialled again only after the longest wait, and the log says why, once.
#[tokio::test]
async fn an_older_claudia_at_a_places_address_ends_the_connection_with_version() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let scratch = Scratch::new("older");
    let this = scratch.device();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let stream = TcpStream::connect(listener.local_addr().unwrap()).await.unwrap();
    let older = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        stream.write_all(b"claudia\0\0\0\0\x02").await.unwrap();
        let _ = stream.read_to_end(&mut Vec::new()).await;
    });
    let side = Side::Dialler {
        document: LETTER,
        device: NOBODY,
    };
    let ended = connect(stream, &this, side).await;
    assert_eq!(ended, Ended::Closed(ClosingReason::Version));
    assert_eq!(wait_after(ended, 0), WAIT_AFTER_REFUSAL);
    let later = tokio::time::Instant::now() + Duration::from_secs(61);
    assert_eq!(this.older.lock().unwrap().one_more(later), Some(1), "said once already");
    older.await.unwrap();
}

/// Must not break: E18.13. Ben took his file out, and Ana's device heard of it while his was still refusing her connection for
/// it: once the file is back, she connects at once, and does not wait out the 30 s of that refusal (D3164, D3225).
#[tokio::test]
async fn must_not_break_a_file_that_went_while_its_connection_was_refused_connects_at_once_when_it_is_back() {
    use std::collections::BTreeSet;

    use crate::connection::testing::{PlayedEnd, device_key};
    use crate::connection::wire::{ConnectionEnd, DeviceHello, Message, encode};
    use crate::places::Met;
    use tokio::io::AsyncWriteExt;
    let scratch = Scratch::new("refused-as-it-went");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let ben = device_key(5).id();
    let this = ThisEnd::knowing(scratch.documents(), ben, Some(&address.to_string()));
    let met = Met {
        device: ben,
        hello: DeviceHello {
            name: "Ben's laptop".into(),
            port: address.port(),
        },
        address,
        reached: Reached::AsPlace(ben, DeviceAddress::typed(&address.to_string()).unwrap()),
    };
    let link = this.places.met(met).unwrap();
    link.tags_came(BTreeSet::from([LETTER])).unwrap();
    let dialling = tokio::spawn({
        let this = Arc::clone(&this);
        async move { dial_document(&this, ben, LETTER).await }
    });
    let (stream, _) = listener.accept().await.unwrap();
    let mut played = PlayedEnd::meet(stream, ConnectionEnd::Listener, &device_key(5)).await;
    link.tags_came(BTreeSet::new()).unwrap();
    let refusal = encode(&Message::Closing(ClosingReason::NotHere));
    played.writer.write_all(&refusal).await.unwrap();
    played.writer.flush().await.unwrap();
    while played.incoming.next().await.is_ok() {}
    link.tags_came(BTreeSet::from([LETTER])).unwrap();
    let again = timeout(Duration::from_secs(5), listener.accept()).await;
    assert!(again.is_ok(), "it waits out the refusal of before");
    dialling.abort();
}

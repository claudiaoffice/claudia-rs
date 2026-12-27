use std::path::PathBuf;

use claudia_core::replication::{AllowAll, AuthorId, Dot, OpeningId, Primitives, Replica};

use super::*;
use crate::program::{DataFolder, DocumentId};

mod capped;

/// The id of the device under test.
const DEVICE: DeviceId = DeviceId([3; 32]);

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
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn a_dialler_that_reaches_its_own_listener_stops() {
    let scratch = Scratch::new("itself");
    let documents = scratch.documents();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let kept = KeptConnections::new();
    tokio::spawn(listen(
        Arc::clone(&documents),
        Arc::clone(&kept),
        listener,
        ListenerCaps::default(),
        DEVICE,
    ));
    let dialled = timeout(
        Duration::from_secs(10),
        dial(documents, kept, letter(), DEVICE, address),
    )
    .await;
    assert!(dialled.is_ok(), "the dialler went on dialling itself");
}

/// With the clock paused: a dialler whose attempts fail dials again and again, and never stops.
#[tokio::test(start_paused = true)]
async fn a_dialler_whose_attempts_fail_goes_on_dialling() {
    let scratch = Scratch::new("nobody");
    let nobody = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = nobody.local_addr().unwrap().to_string();
    drop(nobody);
    let dialled = timeout(
        Duration::from_secs(30),
        dial(scratch.documents(), KeptConnections::new(), letter(), DEVICE, address),
    )
    .await;
    assert!(dialled.is_err());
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
        assert_eq!(wait_after(ended, 0), Some(Duration::ZERO), "{ended:?}");
        assert_eq!(wait_after(ended, u64::MAX), Some(DIAL_AT_ONCE_WITHIN), "{ended:?}");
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
    ] {
        assert_eq!(wait_after(Ended::Closed(reason), 0), Some(WAIT_AFTER_REFUSAL));
        assert_eq!(wait_after(Ended::ClosedByOther(reason), 0), Some(WAIT_AFTER_REFUSAL));
    }
}

#[test]
fn a_dialler_that_reached_itself_dials_that_address_no_more() {
    assert_eq!(wait_after(Ended::Closed(ClosingReason::ReachedItself), 0), None);
    assert_eq!(wait_after(Ended::ClosedByOther(ClosingReason::ReachedItself), 0), None);
}

#[test]
fn after_a_failed_attempt_a_dialler_waits_a_second_a_quarter_either_way() {
    assert_eq!(again(0), Duration::from_millis(750));
    assert_eq!(again(u64::MAX / 2), Duration::from_secs(1));
    assert_eq!(again(u64::MAX), Duration::from_millis(1250));
}

/// D3164: a dialler whose connection closed "twice" dials again only once a kept connection ended, and then at once.
/// The dialler is the device with the larger program run id, and it keeps a connection the other dialled: that one
/// wins by D3161's rule, so the dialler's own closes "twice".
#[tokio::test]
async fn a_dialler_whose_connection_closed_twice_dials_again_once_a_kept_one_ended() {
    let (one, other) = (Scratch::new("twice-one"), Scratch::new("twice-other"));
    let devices = [one.documents(), other.documents()];
    let runs = devices
        .each_ref()
        .map(|documents| documents.program_run_id(LETTER).unwrap().to_bytes());
    let (dialler, listener_end) = if runs[0] > runs[1] { (0, 1) } else { (1, 0) };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    tokio::spawn(listen(
        Arc::clone(&devices[listener_end]),
        KeptConnections::new(),
        listener,
        ListenerCaps::default(),
        DEVICE,
    ));
    let kept = KeptConnections::new();
    let mut counts = kept.counts();
    let dialled_by_the_other = kept.keep(letter(), runs[dialler], runs[listener_end], false).unwrap();
    let dialling = tokio::spawn(dial(
        Arc::clone(&devices[dialler]),
        Arc::clone(&kept),
        letter(),
        DEVICE,
        address,
    ));
    let refused = counts.wait_for(|counts| counts.met >= 2);
    timeout(Duration::from_secs(10), refused).await.unwrap().unwrap();
    assert_eq!(counts.borrow().kept, 1);
    drop(dialled_by_the_other);
    let dialled_again = counts.wait_for(|counts| counts.met >= 3 && counts.kept == 1);
    timeout(Duration::from_secs(10), dialled_again).await.unwrap().unwrap();
    dialling.abort();
}

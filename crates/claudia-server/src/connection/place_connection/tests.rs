//! A place connection against a scripted other end, on a stream in memory: who may stay, and what a stranger is told.

use std::path::PathBuf;
use std::sync::Arc;

use claudia_core::replication::{AllowAll, AuthorId, Dot, OpeningId, Primitives, Replica};
use claudia_document_file::JsonLinesStore;
use tokio::io::{AsyncWriteExt, ReadHalf, WriteHalf, duplex};

use super::*;
use crate::connection::caps::{Admissions, ListenerCaps};
use crate::connection::exchange::{Side, run as run_connection};
use crate::connection::testing::{Bytes, PlayedEnd, device_key};
use crate::connection::wire::{ConnectionEnd, DeviceId, Offer, OfferAnswer, OfferId, OfferedApp};
use crate::documents::Documents;
use crate::program::DataFolder;

const LETTER: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(0x4d),
    counter: 1,
});

/// The scripted device.
fn other_device() -> DeviceId {
    device_key(5).id()
}

const OFFER: OfferId = OfferId([8; 16]);

/// A data folder of its own with the document [`LETTER`], deleted when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir()
            .join("claudia-server-tests")
            .join(format!("{}-place-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let store = crate::claudia_file::open(&path, &LETTER.to_string()).unwrap();
        let mut maker = Replica::open(LETTER.creating_step().opening, store, &AllowAll).unwrap();
        maker.create(AuthorId(7), 0, Primitives::default(), &AllowAll).unwrap();
        Self(path)
    }

    /// The device that has the letter, and knows `place`.
    fn device(&self, place: DeviceId) -> Arc<ThisEnd<JsonLinesStore>> {
        ThisEnd::knowing(
            Arc::new(Documents::new(DataFolder::lock(&self.0).unwrap())),
            place,
            None,
        )
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The other end, scripted.
struct Other {
    incoming: Incoming<ReadHalf<Box<dyn Bytes>>>,
    writer: WriteHalf<Box<dyn Bytes>>,
    naming: DocumentNaming,
    /// The device under test, as it proved.
    device: DeviceId,
    ended: tokio::task::JoinHandle<Ended>,
}

impl Other {
    async fn dials(this: &Arc<ThisEnd<JsonLinesStore>>) -> Self {
        let in_hello = Admissions::new(ListenerCaps::default())
            .admit([10, 0, 0, 9].into())
            .unwrap()
            .in_hello;
        let mut other = Self::meets(this, Side::Listener { in_hello }, ConnectionEnd::Dialler).await;
        other.says_hello().await;
        other
    }

    /// The other end, `end`, of a connection whose end `side` is under test, the preambles exchanged.
    async fn meets(this: &Arc<ThisEnd<JsonLinesStore>>, side: Side, end: ConnectionEnd) -> Self {
        let (ours, theirs) = duplex(1 << 20);
        let this = Arc::clone(this);
        let ended = tokio::spawn(async move {
            let address = SocketAddr::from(([10, 0, 0, 9], 50_000));
            run_connection(ours, address, &this, side).await
        });
        let played = PlayedEnd::meet(theirs, end, &device_key(5)).await;
        Self {
            incoming: played.incoming,
            writer: played.writer,
            naming: played.naming,
            device: played.device,
            ended,
        }
    }

    async fn says_hello(&mut self) {
        let hello = DeviceHello {
            name: "Ana's laptop".into(),
            port: 9000,
        };
        self.says(&Message::DeviceHello(hello)).await;
    }

    async fn says(&mut self, message: &Message) {
        self.writer.write_all(&encode(message)).await.unwrap();
        self.writer.flush().await.unwrap();
    }

    /// The next message other than a ping.
    async fn hears(&mut self) -> Message {
        loop {
            match self.incoming.next().await.unwrap() {
                Received::Message(Message::Ping) => {}
                Received::Message(message) => return message,
                other @ Received::Unknown(_) => panic!("not a message: {other:?}"),
            }
        }
    }

    /// Pings for `seconds`, so that the connection is not quiet.
    async fn stays(&mut self, seconds: u64) {
        for _ in 0..seconds {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let _ = self.writer.write_all(&encode(&Message::Ping)).await;
        }
    }
}

fn thesis() -> Message {
    Message::Offer(Offer {
        offer: OFFER,
        name: "Thesis".into(),
        app: OfferedApp::Composes,
        size: 240_000,
    })
}

/// Must not break: E18.14. The key risk of being reached on the network: a stranger learns more than the device's name and
/// id (D3187).
#[tokio::test(start_paused = true)]
async fn must_not_break_a_stranger_that_offers_nothing_learns_the_name_and_id_and_is_let_go() {
    let scratch = Scratch::new("stranger");
    let this = scratch.device(DeviceId([1; 32]));
    let mut other = Other::dials(&this).await;
    let own = this.places.this_device();
    assert_eq!(other.device, own.id);
    let expected = DeviceHello {
        name: own.name.clone(),
        port: 0,
    };
    assert_eq!(other.hears().await, Message::DeviceHello(expected));
    other.stays(4).await;
    assert!(!other.ended.is_finished());
    other.stays(2).await;
    assert_eq!(other.hears().await, Message::Closing(ClosingReason::NoPlace));
    assert_eq!(other.ended.await.unwrap(), Ended::Closed(ClosingReason::NoPlace));
}

#[tokio::test(start_paused = true)]
async fn a_stranger_whose_offer_waits_stays_and_goes_once_it_is_declined() {
    let scratch = Scratch::new("offer-waits");
    let this = scratch.device(DeviceId([1; 32]));
    let mut other = Other::dials(&this).await;
    other.hears().await;
    other.says(&thesis()).await;
    other.stays(20).await;
    this.places.answer(OFFER, false).unwrap();
    let answer = OfferAnswer {
        offer: OFFER,
        accepted: false,
    };
    assert_eq!(other.hears().await, Message::OfferAnswer(answer));
    // It may offer another document meanwhile.
    other.stays(4).await;
    assert!(!other.ended.is_finished());
    other.stays(4).await;
    assert_eq!(other.hears().await, Message::Closing(ClosingReason::NoPlace));
}

#[tokio::test]
async fn a_stranger_that_asks_for_documents_or_sends_a_long_frame_is_closed() {
    let scratch = Scratch::new("asks");
    let this = scratch.device(DeviceId([1; 32]));
    let long = vec![crate::connection::wire::DocumentTag([1; 32]); 1000];
    for (tags, reason) in [(Vec::new(), ClosingReason::NoPlace), (long, ClosingReason::Limit)] {
        let mut other = Other::dials(&this).await;
        other.hears().await;
        other.says(&Message::Tags(tags)).await;
        assert_eq!(other.hears().await, Message::Closing(reason));
        assert_eq!(other.ended.await.unwrap(), Ended::Closed(reason));
    }
}

#[tokio::test]
async fn a_place_is_told_the_tags_and_what_both_have_is_found() {
    let scratch = Scratch::new("tags");
    let this = scratch.device(other_device());
    let mut other = Other::dials(&this).await;
    other.hears().await;
    assert_eq!(other.hears().await, Message::Tags(vec![other.naming.theirs(LETTER)]));
    assert!(this.places.common_with()[0].1.is_empty());
    let not_here = DocumentId::of_creating_step(Dot {
        opening: OpeningId::from_random(0x4e),
        counter: 1,
    });
    let tags = vec![other.naming.ours(not_here), other.naming.ours(LETTER)];
    let mut changes = this.places.changes();
    changes.mark_unchanged();
    other.says(&Message::Tags(tags)).await;
    changes.changed().await.unwrap();
    assert_eq!(this.places.common_with(), [(other_device(), BTreeSet::from([LETTER]))]);
    other.says(&Message::CaughtUp).await;
    assert_eq!(other.hears().await, Message::Closing(ClosingReason::Malformed));
}

/// A document that opens later is told by itself.
#[tokio::test(start_paused = true)]
async fn a_place_is_told_again_when_the_documents_here_change() {
    let scratch = Scratch::new("tags-change");
    let this = scratch.device(other_device());
    let mut other = Other::dials(&this).await;
    other.hears().await;
    other.hears().await;
    let wanted = crate::new_document::new_document("Ana", "");
    let created = this.documents.create(wanted).await.unwrap().document();
    let Message::Tags(tags) = other.hears().await else {
        panic!("the tags again");
    };
    assert_eq!(tags.len(), 2);
    assert!(tags.contains(&other.naming.theirs(created)));
    this.documents.stop().await;
}

/// Must not break: E18.13. The key risk of a file that is taken out for a moment: the place never hears that it went, and once it
/// is back waits out the 30 s of a refusal (D3164). So it is told at once: here, no other look at the documents ever comes.
#[tokio::test]
async fn must_not_break_a_place_is_told_at_once_that_a_file_went_and_that_it_is_back() {
    let scratch = Scratch::new("tags-as-a-file-goes");
    let known = Arc::into_inner(scratch.device(other_device())).unwrap();
    let this = Arc::new(ThisEnd {
        look_every: Duration::from_secs(3600),
        ..known
    });
    let mut other = Other::dials(&this).await;
    other.hears().await;
    assert_eq!(other.hears().await, Message::Tags(vec![other.naming.theirs(LETTER)]));
    let file = scratch.0.join("Claudia").join(format!("{LETTER}.claudia"));
    let away = scratch.0.join("away");
    std::fs::rename(&file, &away).unwrap();
    this.documents.look_again().await.unwrap();
    // One that is missed for a second is gone, and one that is there for a second is back.
    let a_second_goes_by = Duration::from_millis(1100);
    tokio::time::sleep(a_second_goes_by).await;
    this.documents.look_again().await.unwrap();
    assert_eq!(other.hears().await, Message::Tags(Vec::new()));
    std::fs::rename(&away, &file).unwrap();
    this.documents.look_again().await.unwrap();
    other.says(&Message::Ping).await;
    tokio::time::sleep(a_second_goes_by).await;
    this.documents.look_again().await.unwrap();
    assert_eq!(other.hears().await, Message::Tags(vec![other.naming.theirs(LETTER)]));
    this.documents.stop().await;
}

/// Must not break: E18.14. The key risk of common documents: Ben accepted one that Ana has, and his device never asks hers for it.
/// Here the tags are to be said again at the very moment at which the document begins to come.
#[tokio::test]
async fn must_not_break_a_document_that_begins_to_come_as_the_tags_are_said_is_one_both_have() {
    let scratch = Scratch::new("tags-as-it-comes");
    let this = scratch.device(other_device());
    let mut other = Other::dials(&this).await;
    other.hears().await;
    other.hears().await;
    let thesis = DocumentId::of_creating_step(Dot {
        opening: OpeningId::from_random(0x7e),
        counter: 1,
    });
    let mut changes = this.places.changes();
    changes.mark_unchanged();
    other.says(&Message::Tags(vec![other.naming.ours(thesis)])).await;
    changes.changed().await.unwrap();
    assert!(this.places.common_with()[0].1.is_empty());
    let said = async {
        // Polled right after the fetch, which began in the same turn: the connection has seen nothing of it yet.
        while !this.documents.here().contains(&thesis) {
            tokio::task::yield_now().await;
        }
        this.places.tags_are_to_be_said(other_device());
        let Message::Tags(tags) = other.hears().await else {
            panic!("the tags again");
        };
        assert!(tags.contains(&other.naming.theirs(thesis)));
    };
    tokio::select! {
        biased;
        ended = this.documents.fetch(thesis) => panic!("it does not come: {ended:?}"),
        () = said => {}
    }
    assert_eq!(this.places.common_with(), [(other_device(), BTreeSet::from([thesis]))]);
    this.documents.stop().await;
}

/// Must not break: E18.14. The key risk of the limits: a stranger that never stops sending never has to go, and strangers
/// take every connection there is.
#[tokio::test(start_paused = true)]
async fn must_not_break_a_stranger_that_never_stops_sending_is_let_go_all_the_same() {
    let scratch = Scratch::new("flood");
    let this = scratch.device(DeviceId([1; 32]));
    let Other { mut writer, ended, .. } = Other::dials(&this).await;
    let pings = encode(&Message::Ping).repeat(4096);
    // The stream's buffer is full whenever the connection reads.
    let flood = tokio::spawn(async move { while writer.write_all(&pings).await.is_ok() {} });
    for _ in 0..60 {
        tokio::time::advance(Duration::from_secs(1)).await;
        for _ in 0..100 {
            tokio::task::yield_now().await;
        }
    }
    assert!(ended.is_finished(), "it is still there after a minute");
    flood.abort();
}

/// A device that still knows this one says at once which documents it has, however many: this one dialled it, and is about to
/// send it something.
#[tokio::test]
async fn a_stranger_this_device_dialled_may_send_the_tags_of_many_documents() {
    let scratch = Scratch::new("many-tags");
    let this = scratch.device(DeviceId([1; 32]));
    let file = crate::places::OfferedFile {
        name: "Thesis".into(),
        app: OfferedApp::Composes,
        size: 1,
    };
    let to = crate::places::SendTo::Address(crate::places::DeviceAddress::typed("10.0.0.9").unwrap());
    let offer = this.places.send(LETTER, &file, &to).unwrap().unwrap();
    let side = Side::PlaceDialler {
        reached: Reached::ForOffer(offer),
    };
    let mut other = Other::meets(&this, side, ConnectionEnd::Listener).await;
    assert!(matches!(other.hears().await, Message::DeviceHello(_)));
    other.says_hello().await;
    assert!(matches!(other.hears().await, Message::Offer(_)));
    let tags = vec![crate::connection::wire::DocumentTag([1; 32]); 1000];
    other.says(&Message::Tags(tags)).await;
    let accepted = OfferAnswer { offer, accepted: true };
    other.says(&Message::OfferAnswer(accepted)).await;
    assert!(matches!(other.hears().await, Message::OfferedDocument(_)));
}

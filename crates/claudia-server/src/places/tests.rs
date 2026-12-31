//! Two devices' places joined by connections that carry their messages in order, and break when a test says so. The
//! network, the documents and the clock are the test's.

use std::collections::VecDeque;
use std::net::SocketAddr;

use proptest::prelude::*;

use claudia_encrypt::DeviceKey;

use super::*;
use crate::connection::wire::{ClosingReason, DeviceHello, Message, OfferedApp, OfferedDocument};
use crate::program::random;

mod crossing;
mod managing;
mod strangers;

/// A device of a test, with a data folder of its own.
struct Side {
    places: Arc<Places>,
    folder: std::path::PathBuf,
    /// The documents it has.
    has: BTreeSet<DocumentId>,
    ip: [u8; 4],
}

impl Drop for Side {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn document(number: u64) -> DocumentId {
    use claudia_core::replication::{Dot, OpeningId};
    let opening = OpeningId::from_random(number.into());
    DocumentId::of_creating_step(Dot { opening, counter: 1 })
}

fn file(name: &str) -> OfferedFile {
    OfferedFile {
        name: name.into(),
        app: OfferedApp::Composes,
        size: 240_000,
    }
}

impl Side {
    /// A device called `name` at `10.0.0.<number>`.
    fn new(name: &str, number: u8) -> Self {
        let folder = std::env::temp_dir().join(format!("claudia-server-places-{:016x}", random::draw().unwrap()));
        std::fs::create_dir_all(&folder).unwrap();
        // Written here and not by the device, which flushes it: the tests make a thousand of them, and others need the disk.
        let key = DeviceKey::draw().unwrap().private().unwrap();
        std::fs::write(
            folder.join("device.toml"),
            format!("format = 1\nkey = \"{}\"\nname = \"{name}\"\n", hex::to_hex(&key[..])),
        )
        .unwrap();
        Self {
            places: Arc::new(Places::open(&folder).unwrap()),
            folder,
            has: BTreeSet::new(),
            ip: [10, 0, 0, number],
        }
    }

    fn id(&self) -> DeviceId {
        self.places.this_device().id
    }

    fn at(&self) -> SendTo {
        let [a, b, c, d] = self.ip;
        SendTo::Address(DeviceAddress::typed(&format!("{a}.{b}.{c}.{d}")).unwrap())
    }

    /// Reached as a place at its address.
    fn as_place(&self) -> Reached {
        let SendTo::Address(address) = self.at() else {
            unreachable!()
        };
        Reached::AsPlace(self.id(), address)
    }

    /// The state the pages show of its only place.
    fn place(&self) -> PlaceShown {
        self.places.shown().borrow().places[0].clone()
    }

    fn hello(&self) -> DeviceHello {
        DeviceHello {
            name: self.places.this_device().name,
            port: DEVICE_PORT,
        }
    }

    /// Sends a document, as when nobody is connected yet.
    fn sends(&self, number: u64, name: &str, to: &SendTo) -> OfferId {
        self.places.send(document(number), &file(name), to).unwrap().unwrap()
    }

    /// The states the pages show of what others offer, with the documents' names.
    fn received(&self) -> Vec<(String, &'static str)> {
        let shown = self.places.shown().borrow().clone();
        shown
            .received
            .iter()
            .map(|received| (received.file.name.clone(), received.state))
            .collect()
    }

    fn sent(&self) -> Vec<(String, &'static str)> {
        let shown = self.places.shown().borrow().clone();
        shown
            .sent
            .iter()
            .map(|sent| (sent.file.name.clone(), sent.state))
            .collect()
    }

    /// The first offer of another that the person is asked about.
    fn asked(&self) -> Option<OfferId> {
        let state = self.places.state();
        let mut asked = state
            .offers
            .received
            .iter()
            .filter(|received| received.state == ReceivedState::Asked);
        asked.next().map(|received| received.offer)
    }

    /// Fetches what was accepted, as `connection` does.
    fn fetches(&mut self) {
        for document in self.places.documents_to_fetch() {
            self.has.insert(document);
            self.places.arrived(document, None);
        }
    }
}

/// What travels one way on a connection.
#[derive(Debug)]
enum Travels {
    Message(Message),
    Tags(BTreeSet<DocumentId>),
    Closing,
}

/// One end of a connection: what counts there, and what is on its way to it.
struct End {
    link: Option<PlaceLink>,
    coming: VecDeque<Travels>,
}

/// A connection between two devices.
struct Joined {
    ends: [End; 2],
}

impl Joined {
    /// `dialler` reaches `other`: both say their hellos.
    fn new(dialler: &Side, other: &Side, reached: Reached) -> Result<Self, ClosingReason> {
        let address = |side: &Side| SocketAddr::from((side.ip, 50_000));
        let end = |link| End {
            link: Some(link),
            coming: VecDeque::new(),
        };
        let its = other.places.met(Met {
            device: dialler.id(),
            hello: dialler.hello(),
            address: address(dialler),
            reached: Reached::ItDialled,
        });
        // The listener's hello comes whatever it decided.
        let ours = dialler.places.met(Met {
            device: other.id(),
            hello: other.hello(),
            address: address(other),
            reached,
        });
        Ok(Self {
            ends: [end(ours?), end(its?)],
        })
    }

    /// Carries what one of the ends has to say, or lets one message arrive: whether anything happened.
    async fn step(&mut self, sides: [&Side; 2]) -> bool {
        for here in 0..2 {
            let there = 1 - here;
            let said = match &mut self.ends[here].link {
                Some(link) => tokio::time::timeout(Duration::ZERO, link.next()).await.ok(),
                None => None,
            };
            if let Some(said) = said {
                let travels = match said {
                    ToSay::Message(message) => Travels::Message(message),
                    ToSay::Tags => Travels::Tags(sides[here].has.clone()),
                    ToSay::Hello => Travels::Message(Message::DeviceHello(sides[here].hello())),
                    ToSay::AnotherCounts | ToSay::LetGo => Travels::Closing,
                };
                if matches!(travels, Travels::Closing) {
                    self.ends[here].link = None;
                }
                self.ends[there].coming.push_back(travels);
                return true;
            }
            if let Some(came) = self.ends[here].coming.pop_front() {
                self.arrives(here, came, sides[here]);
                return true;
            }
        }
        false
    }

    fn arrives(&mut self, here: usize, came: Travels, side: &Side) {
        let Some(link) = &self.ends[here].link else {
            return;
        };
        let taken = match came {
            Travels::Message(message) => link.came(message),
            Travels::Tags(theirs) => link.tags_came(&theirs & &side.has),
            Travels::Closing => {
                self.ends[here].link = None;
                return;
            }
        };
        if taken.is_err() {
            self.ends[here].link = None;
            self.ends[1 - here].coming.push_back(Travels::Closing);
        }
    }

    /// Carries everything until nothing more is to be said.
    async fn settle(&mut self, sides: [&Side; 2]) {
        while self.step(sides).await {}
    }

    fn is_up(&self) -> bool {
        self.ends.iter().all(|end| end.link.is_some())
    }
}

/// Ana's device and Ben's, and "Thesis" sent to his address, his device reached.
async fn thesis_sent() -> (Side, Side, OfferId, Joined) {
    let (mut ana, ben) = (Side::new("Ana's laptop", 1), Side::new("Ben's laptop", 2));
    ana.has.insert(document(1));
    let offer = ana.sends(1, "Thesis", &ben.at());
    let mut joined = Joined::new(&ana, &ben, Reached::ForOffer(offer)).unwrap();
    joined.settle([&ana, &ben]).await;
    (ana, ben, offer, joined)
}

/// No offer.
fn shows_nothing() -> Vec<(String, &'static str)> {
    Vec::new()
}

fn shows(state: &'static str) -> Vec<(String, &'static str)> {
    vec![("Thesis".to_owned(), state)]
}

#[tokio::test]
async fn ben_accepts_and_each_becomes_a_place_of_the_other() {
    let (ana, mut ben, offer, mut joined) = thesis_sent().await;
    let asked = ben.places.shown().borrow().received[0].clone();
    assert_eq!(
        (asked.from.as_str(), asked.from_address.as_str()),
        ("Ana's laptop", "10.0.0.1")
    );
    assert_eq!(
        (asked.state, asked.from_a_place, asked.document),
        ("asked", false, None)
    );
    assert_eq!(ana.sent(), shows("waiting"));
    assert_eq!(ana.places.shown().borrow().sent[0].to, "Ben's laptop");
    assert!(ana.places.shown().borrow().places.is_empty());

    ben.places.answer(offer, true).unwrap();
    joined.settle([&ana, &ben]).await;
    assert_eq!((ana.sent(), ben.received()), (shows("accepted"), shows("coming")));
    ben.fetches();
    assert_eq!(ben.received(), shows("arrived"));
    let arrived = ben.places.shown().borrow().received[0].document.clone();
    assert_eq!(arrived, Some(document(1).to_string()));
    for (side, name, address) in [(&ana, "Ben's laptop", "10.0.0.2"), (&ben, "Ana's laptop", "10.0.0.1")] {
        let places = side.places.shown().borrow().places.clone();
        assert_eq!(places.len(), 1);
        assert_eq!(
            (places[0].name.as_str(), places[0].address.as_deref()),
            (name, Some(address))
        );
        assert_eq!(places[0].state, "online");
        let again = Places::open(&side.folder).unwrap();
        assert_eq!(again.shown().borrow().places[0].name, name);
    }
    assert!(joined.is_up());
    ben.places.dismiss(offer).unwrap();
    ana.places.dismiss(offer).unwrap();
    assert_eq!((ana.sent(), ben.received()), (shows_nothing(), shows_nothing()));
}

#[tokio::test]
async fn ben_declines_and_neither_is_a_place() {
    let (ana, ben, offer, mut joined) = thesis_sent().await;
    ben.places.answer(offer, false).unwrap();
    joined.settle([&ana, &ben]).await;
    assert_eq!(ana.sent(), shows("declined"));
    assert_eq!(ben.received(), shows_nothing());
    assert!(!ana.places.is_place(ben.id()) && !ben.places.is_place(ana.id()));
    assert!(!joined.is_up(), "the two have nothing more to say");
    assert_eq!(ben.places.answer(offer, true), Err(NoLongerPossible));
}

#[tokio::test]
async fn ana_takes_it_back_and_ben_is_told() {
    let (ana, ben, offer, mut joined) = thesis_sent().await;
    assert_eq!(ben.places.dismiss(offer), Err(NoLongerPossible));
    assert_eq!(ana.places.dismiss(offer), Err(NoLongerPossible));
    ana.places.take_back(offer).unwrap();
    joined.settle([&ana, &ben]).await;
    assert_eq!(ana.sent(), shows_nothing());
    assert_eq!(ben.received(), shows("withdrawn"));
    assert_eq!(ben.places.answer(offer, true), Err(NoLongerPossible));
    assert_eq!(ana.places.take_back(offer), Err(NoLongerPossible));
}

/// Must not break: E18.14. The key risk of sending: the two disagree about whether it was accepted, as when an accept and
/// a withdrawal cross.
#[tokio::test]
async fn must_not_break_of_an_accept_and_a_withdrawal_that_cross_the_withdrawal_counts() {
    let (ana, ben, offer, mut joined) = thesis_sent().await;
    ben.places.answer(offer, true).unwrap();
    ana.places.take_back(offer).unwrap();
    joined.settle([&ana, &ben]).await;
    assert_eq!(ben.received(), shows("withdrawn"));
    assert!(!ana.places.is_place(ben.id()) && !ben.places.is_place(ana.id()));
}

#[tokio::test(start_paused = true)]
async fn a_short_break_keeps_the_question_and_a_longer_one_ends_it() {
    let (ana, ben, offer, joined) = thesis_sent().await;
    let clocks = [&ana, &ben].map(|side| {
        let places = Arc::clone(&side.places);
        tokio::spawn(async move { places.give_up_after_a_break().await })
    });
    tokio::task::yield_now().await;
    drop(joined);
    tokio::time::sleep(Duration::from_secs(9)).await;
    assert_eq!((ana.sent(), ben.received()), (shows("waiting"), shows("asked")));
    assert_eq!(ana.places.offers_to_dial(), [offer]);
    let mut joined = Joined::new(&ana, &ben, Reached::ForOffer(offer)).unwrap();
    joined.settle([&ana, &ben]).await;
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert_eq!((ana.sent(), ben.received()), (shows("waiting"), shows("asked")));
    drop(joined);
    tokio::time::sleep(Duration::from_millis(10_010)).await;
    assert_eq!((ana.sent(), ben.received()), (shows("not_reached"), shows("withdrawn")));
    assert_eq!(ana.places.offers_to_dial().len(), 0);
    for clock in clocks {
        clock.abort();
    }
}

#[tokio::test]
async fn an_answer_given_during_a_break_reaches_ana_on_the_next_connection() {
    let (ana, ben, offer, joined) = thesis_sent().await;
    drop(joined);
    ben.places.answer(offer, true).unwrap();
    assert_eq!(ana.sent(), shows("waiting"));
    let mut joined = Joined::new(&ana, &ben, Reached::ForOffer(offer)).unwrap();
    joined.settle([&ana, &ben]).await;
    assert_eq!((ana.sent(), ben.received()), (shows("accepted"), shows("coming")));
}

/// Ben waits for two documents of Ana's: each ends on its own, and one that comes from a third device is not Ana's.
#[tokio::test]
async fn a_document_waited_for_arrives_or_could_not_be_kept_and_no_other_with_it() {
    let (ana, ben, offer, mut joined) = thesis_sent().await;
    ben.places.answer(offer, true).unwrap();
    joined.settle([&ana, &ben]).await;
    let letter = ana.sends(2, "Letter", &SendTo::Place(ben.id()));
    joined.settle([&ana, &ben]).await;
    ben.places.answer(letter, true).unwrap();
    joined.settle([&ana, &ben]).await;
    assert_eq!(ben.places.documents_to_fetch(), [document(1), document(2)]);
    let is_over = async |number| {
        let over = ben.places.no_longer_coming(document(number));
        tokio::time::timeout(Duration::ZERO, over).await.is_ok()
    };
    let states = || {
        let mut shown = ben.received();
        shown.sort();
        shown.into_iter().map(|(_, state)| state).collect::<Vec<_>>()
    };
    ben.places.arrived(document(1), Some(DeviceId([1; 32])));
    assert_eq!(states(), ["coming", "coming"], "from a device that offered nothing");
    assert!(!is_over(1).await && !is_over(2).await);
    ben.places.could_not_keep(document(2));
    assert_eq!(states(), ["failed", "coming"]);
    assert!(!is_over(1).await && is_over(2).await);
    ben.places.arrived(document(1), Some(ana.id()));
    assert_eq!(states(), ["failed", "arrived"]);
    assert!(is_over(1).await);
}

#[tokio::test]
async fn nobody_there_and_ones_own_address_are_told_apart() {
    let ana = Side::new("Ana's laptop", 1);
    let offer = ana.sends(1, "Thesis", &ana.at());
    assert_eq!(ana.places.dial_for(offer).unwrap().0.shown(), "10.0.0.1");
    let itself = Joined::new(&ana, &ana, Reached::ForOffer(offer));
    assert_eq!(itself.err(), Some(ClosingReason::ReachedItself));
    assert_eq!(ana.sent(), shows("own_device"));
    ana.places.dismiss(offer).unwrap();
    let offer = ana.sends(1, "Thesis", &ana.at());
    assert_eq!(ana.sends(1, "Thesis", &ana.at()), offer, "pressed twice");
    ana.places.not_reached(offer);
    assert_eq!(ana.sent(), shows("not_reached"));
    let nowhere = SendTo::Place(DeviceId([1; 32]));
    assert_eq!(ana.places.send(document(1), &file("Thesis"), &nowhere).unwrap(), None);
}

/// The names of devices and documents reach no log through what is printed for debugging (coding standards §6).
#[tokio::test]
async fn no_name_is_in_what_debug_prints() {
    let (ana, ben, _, _joined) = thesis_sent().await;
    for side in [&ana, &ben] {
        let shown = side.places.shown().borrow().clone();
        let printed = format!(
            "{:?} {:?} {shown:?} {:?}",
            side.places,
            side.places.state(),
            file("Thesis")
        );
        for says in ["Places", "State", "DeviceShown", "240000"] {
            assert!(printed.contains(says), "{printed}");
        }
        assert!(!printed.contains("laptop") && !printed.contains("Thesis"), "{printed}");
    }
}

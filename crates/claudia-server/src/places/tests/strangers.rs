//! What a stranger can do: offer one document, and nothing else (D3202, D3213).

use super::*;

/// A connection a stranger opened to `ben`, its hello said.
pub(super) fn stranger(ben: &Side, number: u8, ip: [u8; 4]) -> PlaceLink {
    ben.places
        .met(Met {
            hello: DeviceHello {
                device: DeviceId([number; 32]),
                name: String::new(),
                port: 0,
            },
            address: (ip, 50_000).into(),
            reached: Reached::ItDialled,
        })
        .unwrap()
}

pub(super) fn offer(number: u8) -> Message {
    Message::Offer(crate::connection::wire::Offer {
        offer: OfferId([number; 16]),
        name: format!("Offer {number}"),
        app: OfferedApp::Composes,
        size: 1,
    })
}

#[test]
fn a_stranger_has_one_question_open_and_learns_of_no_document() {
    let ben = Side::new("Ben's laptop", 2);
    let link = stranger(&ben, 1, [10, 0, 0, 9]);
    assert!(!link.has_a_reason());
    assert_eq!(link.tags_came(BTreeSet::new()), Err(ClosingReason::NoPlace));
    assert_eq!(link.came(offer(1)), Ok(()));
    assert!(link.has_a_reason());
    assert_eq!(
        ben.places.shown().borrow().received[0].from,
        "10.0.0.9",
        "it has no name"
    );
    // The same again, as after a break.
    assert_eq!(link.came(offer(1)), Ok(()));
    // Another takes its place, as after that device was started again: there is one question at a time.
    assert_eq!(link.came(offer(2)), Ok(()));
    assert_eq!(ben.received(), [("Offer 2".to_owned(), "asked")]);
    assert_eq!(ben.places.answer(OfferId([1; 16]), true), Err(NoLongerPossible));
    assert_eq!(ben.places.common_with().len(), 0);
}

#[test]
fn only_so_many_strangers_wait_at_once_and_few_from_one_address() {
    let ben = Side::new("Ben's laptop", 2);
    let mut links = Vec::new();
    for number in 1..=8 {
        let link = stranger(&ben, number, [10, 0, 0, number.div_ceil(2) + 10]);
        assert_eq!(link.came(offer(number)), Ok(()), "{number}");
        links.push(link);
    }
    let full = stranger(&ben, 9, [10, 0, 0, 99]);
    assert_eq!(full.came(offer(9)), Err(ClosingReason::Limit));
    ben.places.answer(OfferId([1; 16]), false).unwrap();
    assert_eq!(full.came(offer(9)), Ok(()));
    ben.places.answer(OfferId([3; 16]), false).unwrap();
    let third_there = stranger(&ben, 10, [10, 0, 0, 13]);
    assert_eq!(third_there.came(offer(10)), Err(ClosingReason::Limit));
}

/// Must not break: E18.14. The key risk of accepting: somebody becomes a place, and so gets the documents, whom the person
/// never accepted.
#[test]
fn must_not_break_nobody_becomes_a_place_by_saying_so() {
    let ben = Side::new("Ben's laptop", 2);
    let named = |number: u8| {
        Message::OfferedDocument(OfferedDocument {
            offer: OfferId([number; 16]),
            document: document(1).creating_step(),
            access_key: document(1).access_key(),
        })
    };
    let link = stranger(&ben, 1, [10, 0, 0, 9]);
    assert_eq!(link.came(named(7)), Err(ClosingReason::Malformed));
    link.came(offer(1)).unwrap();
    assert_eq!(link.came(named(1)), Err(ClosingReason::Malformed));
    let other = stranger(&ben, 2, [10, 0, 0, 8]);
    ben.places.answer(OfferId([1; 16]), true).unwrap();
    assert_eq!(
        other.came(named(1)),
        Err(ClosingReason::Malformed),
        "another device's offer"
    );
    assert_eq!(other.came(offer(1)), Err(ClosingReason::Malformed));
    assert!(!ben.places.is_place(DeviceId([1; 32])) && !ben.places.is_place(DeviceId([2; 32])));
    assert_eq!(link.came(named(1)), Ok(()));
    assert!(ben.places.is_place(DeviceId([1; 32])));
    let place = ben.places.shown().borrow().places[0].clone();
    assert_eq!(place.address, None, "nobody listens there");
}

#[test]
fn a_stranger_says_who_it_is_once() {
    let ben = Side::new("Ben's laptop", 2);
    let link = stranger(&ben, 1, [10, 0, 0, 9]);
    let hello = |device| {
        Message::DeviceHello(DeviceHello {
            device: DeviceId([device; 32]),
            name: "Renamed".into(),
            port: 9000,
        })
    };
    assert_eq!(link.came(hello(1)), Ok(()));
    assert_eq!(link.came(hello(2)), Err(ClosingReason::Malformed));
    assert_eq!(link.came(Message::CaughtUp), Err(ClosingReason::Malformed));
    link.came(offer(1)).unwrap();
    assert_eq!(ben.places.shown().borrow().received[0].from, "Renamed");
}

/// Must not break: E18.14. The key risk of the limits: a stranger gets around them, and fills the page with questions.
#[test]
fn must_not_break_an_offer_made_again_needs_room_like_a_new_one() {
    let ben = Side::new("Ben's laptop", 2);
    let mut links = Vec::new();
    for number in 1..=20 {
        let link = stranger(&ben, number, [10, 0, 0, number]);
        link.came(offer(number)).unwrap();
        link.came(Message::OfferWithdrawn(OfferId([number; 16]))).unwrap();
        links.push(link);
    }
    let made_again = links.iter().zip(1..).map(|(link, number)| link.came(offer(number)));
    assert_eq!(made_again.flatten().count(), 8);
    let asked = ben.received().into_iter().filter(|(_, state)| *state == "asked");
    assert_eq!(asked.count(), 8);
}

/// Of what a stranger took back, the last is shown; what another took back stays until it is read.
#[test]
fn a_question_taken_back_goes_with_the_next_of_the_same_device() {
    let ben = Side::new("Ben's laptop", 2);
    let (link, other) = (stranger(&ben, 1, [10, 0, 0, 9]), stranger(&ben, 2, [10, 0, 0, 8]));
    link.came(offer(1)).unwrap();
    link.came(Message::OfferWithdrawn(OfferId([1; 16]))).unwrap();
    other.came(offer(2)).unwrap();
    let (first, second) = (("Offer 1".to_owned(), "withdrawn"), ("Offer 2".to_owned(), "asked"));
    assert_eq!(ben.received(), [first, second.clone()]);
    link.came(offer(3)).unwrap();
    assert_eq!(ben.received(), [second, ("Offer 3".to_owned(), "asked")]);
}

/// What is logged from info up, as the program logs it.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Must not break: E18.14. The key risk of logging refusals: a stranger connects and offers again and again, and fills the disk.
#[tokio::test(start_paused = true)]
async fn must_not_break_a_stranger_that_offers_without_end_is_one_line_a_minute() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let _logs = tracing::subscriber::set_default(subscriber);
    let ben = Side::new("Ben's laptop", 2);
    let there = [10, 0, 0, 9];
    let waiting = [1, 2].map(|number| {
        let link = stranger(&ben, number, there);
        link.came(offer(number)).unwrap();
        link
    });
    let tries = |times: u8| {
        for _ in 0..times {
            assert_eq!(stranger(&ben, 3, there).came(offer(3)), Err(ClosingReason::Limit));
        }
    };
    tries(100);
    tokio::time::advance(Duration::from_secs(60)).await;
    tries(1);
    drop(waiting);
    let logged = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    let lines: Vec<_> = logged.lines().collect();
    assert_eq!(lines.len(), 2, "{logged}");
    assert!(
        lines[0].contains("count=1") && lines[1].contains("count=100"),
        "{logged}"
    );
}

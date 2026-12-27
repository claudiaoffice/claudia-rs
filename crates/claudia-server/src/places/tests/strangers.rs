//! What a stranger can do: offer one document, and nothing else (D3202, D3213).

use super::*;

/// A connection a stranger opened to `ben`, its hello said.
fn stranger(ben: &Side, number: u8, ip: [u8; 4]) -> PlaceLink {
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

fn offer(number: u8) -> Message {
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
    assert_eq!(link.came(offer(2)), Err(ClosingReason::Limit));
    assert_eq!(ben.received().len(), 1);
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

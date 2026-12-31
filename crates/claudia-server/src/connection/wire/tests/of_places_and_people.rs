//! The kinds of place connections and of people (D3202, D3272): their bytes, pinned, their limits, and that they come back as they went.

use claudia_core::storage::{EpochKeysHash, KeySlotHash, SealedRecordHash};
use claudia_encrypt::AccessKey;
use proptest::collection::vec;
use proptest::prelude::*;

use super::*;
use crate::connection::testing::{PlayedEnd, device_key};

const OFFER: OfferId = OfferId([0x0f; 16]);

fn offer(name: String) -> Offer {
    Offer {
        offer: OFFER,
        name,
        app: OfferedApp::Composes,
        size: 240_000,
    }
}

fn device_hello(name: String) -> DeviceHello {
    DeviceHello { name, port: 8766 }
}

/// Each kind, with its byte and its body written by hand from `postcard`'s specification: numbers are varints, a list and a
/// text have their length first, and an array has not.
fn each_kind() -> [(Message, u8, Vec<u8>); 8] {
    [
        (
            Message::DeviceHello(device_hello("Ben".to_owned())),
            11,
            [&[3][..], b"Ben", &[0xbe, 0x44]].concat(),
        ),
        (
            Message::Tags(vec![DocumentTag([1; 32]), DocumentTag([2; 32])]),
            12,
            [&[2][..], &[1; 32], &[2; 32]].concat(),
        ),
        (
            Message::Offer(offer("Thesis".to_owned())),
            13,
            [&[0x0f; 16][..], &[6], b"Thesis", &[1], &[0x80, 0xd3, 0x0e]].concat(),
        ),
        (
            Message::OfferAnswer(OfferAnswer {
                offer: OFFER,
                accepted: true,
            }),
            14,
            [&[0x0f; 16][..], &[1]].concat(),
        ),
        (Message::OfferWithdrawn(OFFER), 15, vec![0x0f; 16]),
        (
            Message::OfferedDocument(OfferedDocument {
                offer: OFFER,
                document: dot(0x0a7a, 1),
                access_key: AccessKey::new([0xac; 32]),
            }),
            16,
            [&[0x0f; 16][..], &[0; 14], &[0x0a, 0x7a, 1], &[0xac; 32]].concat(),
        ),
        (
            Message::PeopleHave(PeopleHave {
                epoch_keys: vec![EpochKeysHash([2; 32])],
                records: vec![SealedRecordHash([3; 32])],
                key_slots: vec![KeySlotHash([4; 32]), KeySlotHash([5; 32])],
                dropped_openings: vec![OpeningId::from_bytes([6; 16])],
            }),
            17,
            [
                &[1][..],
                &[2; 32],
                &[1],
                &[3; 32],
                &[2],
                &[4; 32],
                &[5; 32],
                &[1],
                &[6; 16],
            ]
            .concat(),
        ),
        (
            Message::People(PeopleBytes {
                epoch_keys: vec![vec![6]],
                records: vec![vec![7, 8]],
                key_slots: vec![vec![9], vec![]],
            }),
            18,
            vec![1, 1, 6, 1, 2, 7, 8, 2, 1, 9, 0],
        ),
    ]
}

#[test]
fn the_bytes_of_every_kind_of_version_0_2_are_pinned() {
    for (message, kind, body) in each_kind() {
        let length = u32::try_from(body.len() + 1).unwrap().to_be_bytes();
        let frame = [&length[..], &[kind], &body].concat();
        assert_eq!(encode(&message), frame, "{message:?}");
        assert_eq!(read(&frame), Ok(Some(Received::Message(message))));
    }
}

#[test]
fn a_frame_of_version_0_2_that_does_not_fill_it_or_does_not_fit_it_is_malformed() {
    for (message, ..) in each_kind() {
        let whole = encode(&message);
        let mut longer = whole.clone();
        longer.push(0);
        longer[3] += 1;
        assert_eq!(read(&longer), Err(WireError::Malformed), "{message:?}");
        let mut shorter = whole;
        shorter.pop();
        shorter[3] -= 1;
        assert_eq!(read(&shorter), Err(WireError::Malformed), "{message:?}");
    }
}

/// Characters count, not bytes.
#[test]
fn a_name_has_200_characters_at_most() {
    assert_eq!(NAME_LIMIT, 200);
    let messages = |characters| {
        let name = "\u{e9}".repeat(characters);
        [
            Message::DeviceHello(device_hello(name.clone())),
            Message::Offer(offer(name)),
        ]
    };
    for message in messages(200) {
        assert_eq!(read(&encode(&message)), Ok(Some(Received::Message(message))));
    }
    for message in messages(201) {
        assert_eq!(read(&encode(&message)), Err(WireError::Limit));
    }
}

#[test]
fn every_app_has_its_byte_and_one_not_known_is_kept() {
    for (byte, app) in [
        (0, OfferedApp::Unknown(0)),
        (1, OfferedApp::Composes),
        (2, OfferedApp::Computes),
        (3, OfferedApp::Creates),
        (4, OfferedApp::Unknown(4)),
    ] {
        assert_eq!(OfferedApp::from(byte), app);
        assert_eq!(u8::from(app), byte);
    }
}

/// Names and keys reach no log (coding standards §6), also when somebody logs a message whole.
#[test]
fn a_message_shown_leaves_out_names_and_keys() {
    let shown = format!("{:?}", each_kind().map(|(message, ..)| message));
    for secret in ["Ben", "Thesis", "172, 172"] {
        assert!(!shown.contains(secret), "{shown}");
    }
    assert!(shown.contains("8766") && shown.contains("240000"), "{shown}");
}

#[tokio::test]
async fn both_ends_know_each_others_tags_and_say_different_ones() {
    let (thesis, diary) = (dot(1, 1), dot(2, 1));
    let [thesis, diary] = [thesis, diary].map(crate::program::DocumentId::of_creating_step);
    let (one, other) = tokio::io::duplex(1 << 16);
    let (ana, ben) = (device_key(1), device_key(2));
    let (dialler, listener) = tokio::join!(
        PlayedEnd::secure(one, ConnectionEnd::Dialler, &ana),
        PlayedEnd::secure(other, ConnectionEnd::Listener, &ben)
    );
    let (dialler, listener) = (dialler.naming, listener.naming);
    assert_eq!(dialler.ours(thesis), listener.theirs(thesis));
    assert_eq!(listener.ours(thesis), dialler.theirs(thesis));
    assert_ne!(dialler.ours(thesis), listener.ours(thesis));
    assert_ne!(dialler.ours(thesis), dialler.ours(diary));
}

proptest! {
    #[test]
    fn messages_of_places_and_people_come_back_as_they_went(
        name in vec(any::<char>(), 0..=200),
        (port, size, app) in (any::<u16>(), any::<u64>(), any::<u8>()),
        hashes in vec(any::<[u8; 32]>(), 0..8),
        bytes in vec(vec(any::<u8>(), 0..300), 0..8),
        accepted in any::<bool>(),
    ) {
        let name: String = name.into_iter().collect();
        let messages = [
            Message::DeviceHello(DeviceHello { port, ..device_hello(name.clone()) }),
            Message::Offer(Offer { size, app: app.into(), ..offer(name) }),
            Message::OfferAnswer(OfferAnswer { offer: OFFER, accepted }),
            Message::Tags(hashes.iter().copied().map(DocumentTag).collect()),
            Message::PeopleHave(PeopleHave {
                epoch_keys: hashes.iter().copied().map(EpochKeysHash).collect(),
                records: hashes.iter().copied().map(SealedRecordHash).collect(),
                key_slots: hashes.iter().copied().map(KeySlotHash).collect(),
                dropped_openings: hashes.iter().map(|&[first, ..]| OpeningId::from_random(first.into())).collect(),
            }),
            Message::People(PeopleBytes { epoch_keys: bytes.clone(), records: bytes.clone(), key_slots: bytes }),
        ];
        for message in messages {
            prop_assert_eq!(read(&encode(&message)), Ok(Some(Received::Message(message))));
        }
    }

    #[test]
    fn random_bodies_of_places_and_people_are_read_or_refused(kind in 11_u8..=18, body in vec(any::<u8>(), 0..200)) {
        let length = u32::try_from(body.len() + 1).unwrap();
        let frame = [&length.to_be_bytes()[..], &[kind], &body].concat();
        prop_assert!(!matches!(read(&frame), Ok(None | Some(Received::Unknown(_)))));
    }
}

use claudia_core::replication::{Dot, OpeningId};

use super::*;

mod version_0_2;

/// The random bytes of a preamble.
const RANDOM: [u8; CONNECTION_RANDOM] = [7; CONNECTION_RANDOM];

fn hello() -> Hello {
    Hello {
        device: DeviceId([0xd1; 32]),
        document: DocumentTag([0x7a; 32]),
        program_run: [1, 2, 3, 4, 5, 6, 7, 8],
        step_formats: vec![1],
    }
}

fn dot(opening: u64, counter: u64) -> Dot {
    Dot {
        opening: OpeningId::from_random(opening),
        counter,
    }
}

/// What a reader that was given `bytes`, after the preamble, reads first.
fn read(bytes: &[u8]) -> Result<Option<Received>, WireError> {
    let mut reader = FrameReader::default();
    reader.push(&preamble(&RANDOM));
    reader.push(bytes);
    assert_eq!(reader.preamble(), Ok(Some(RANDOM)));
    reader.frame()
}

#[test]
fn the_preamble_is_claudia_a_zero_byte_this_builds_version_and_random_bytes() {
    let sent = preamble(&RANDOM);
    assert_eq!(sent, [&b"claudia\0\x00\x00\x00\x03"[..], &[7; 32]].concat());
    assert_eq!((MAJOR, MINOR), (0, 3));
}

/// D3163's numbers, and D3165's for the hello.
#[test]
fn the_limits_are_the_decisions() {
    assert_eq!(FRAME_LIMIT, 5_242_880);
    assert_eq!(SEALED_LIMIT, 4_194_304);
    assert_eq!(HELLO_FRAME_LIMIT, 4_096);
}

#[test]
fn a_frame_over_a_lower_limit_is_refused_from_its_length() {
    let mut reader = FrameReader::default();
    reader.push(&preamble(&RANDOM));
    reader.preamble().unwrap();
    let limit = u32::try_from(HELLO_FRAME_LIMIT).unwrap();
    reader.push(&(limit + 1).to_be_bytes());
    assert_eq!(reader.frame_within(HELLO_FRAME_LIMIT), Err(WireError::Limit));
    let mut reader = FrameReader::default();
    reader.push(&preamble(&RANDOM));
    reader.preamble().unwrap();
    reader.push(&limit.to_be_bytes());
    assert_eq!(reader.frame_within(HELLO_FRAME_LIMIT), Ok(None));
}

/// The bytes of every kind are pinned (D3160, D3165): a change to any is a new version of the peer protocol.
#[test]
fn the_bytes_of_every_kind_are_pinned() {
    let frames: [(Message, &[u8]); 6] = [
        (
            Message::Hello(hello()),
            &[
                &[0, 0, 0, 75, 1],
                &[0xd1; 32][..],
                &[0x7a; 32],
                &[1, 2, 3, 4, 5, 6, 7, 8, 1, 1],
            ]
            .concat(),
        ),
        (
            Message::Have(Have {
                steps: VersionVector::default(),
                locks: VersionVector::default(),
            }),
            &[0, 0, 0, 3, 2, 0, 0],
        ),
        (
            Message::Steps(vec![SealedStep {
                id: dot(5, 2),
                bytes: vec![1, 9],
            }]),
            &[0, 0, 0, 7, 3, 1, 5, 2, 2, 1, 9],
        ),
        (Message::CaughtUp, &[0, 0, 0, 1, 5]),
        (Message::Ping, &[0, 0, 0, 1, 9]),
        (Message::Closing(ClosingReason::Quiet), &[0, 0, 0, 2, 10, 8]),
    ];
    for (message, bytes) in frames {
        assert_eq!(encode(&message), bytes, "{message:?}");
        assert_eq!(read(bytes), Ok(Some(Received::Message(message))));
    }
}

#[test]
fn every_closing_reason_has_its_byte() {
    let reasons = [
        ClosingReason::Version,
        ClosingReason::NotHere,
        ClosingReason::ReachedItself,
        ClosingReason::Twice,
        ClosingReason::StepFormat,
        ClosingReason::Limit,
        ClosingReason::Malformed,
        ClosingReason::Quiet,
        ClosingReason::Stopping,
        ClosingReason::NoPlace,
    ];
    for (byte, reason) in (1..).zip(reasons) {
        assert_eq!(encode(&Message::Closing(reason)), [0, 0, 0, 2, 10, byte]);
    }
    assert_eq!(
        encode(&Message::Closing(ClosingReason::Unknown(77))),
        [0, 0, 0, 2, 10, 77]
    );
    assert_eq!(
        read(&[0, 0, 0, 2, 10, 77]),
        Ok(Some(Received::Message(Message::Closing(ClosingReason::Unknown(77)))))
    );
}

#[test]
fn a_have_carries_both_version_vectors() {
    let mut reader = FrameReader::default();
    reader.push(&preamble(&RANDOM));
    reader.preamble().unwrap();
    let mut replica = claudia_core::replication::Replica::new(OpeningId::from_random(3));
    replica
        .create(
            claudia_core::replication::AuthorId(3),
            0,
            claudia_core::replication::Primitives::default(),
            &claudia_core::replication::AllowAll,
        )
        .unwrap();
    let have = Have {
        steps: replica.history().version_vector().clone(),
        locks: VersionVector::default(),
    };
    reader.push(&encode(&Message::Have(have.clone())));
    assert_eq!(reader.frame(), Ok(Some(Received::Message(Message::Have(have)))));
}

#[test]
fn presence_and_previews_travel_with_their_key_and_number_in_the_clear_and_their_body_as_given() {
    let presence = Message::Presence {
        opening: OpeningId::from_random(0x77),
        number: 3,
        body: vec![1, 2, 3],
    };
    let frame = encode(&presence);
    assert_eq!(frame[4], 7);
    // The opening's 8 bytes, the number and the body's length, each a varint, then the body (D3165).
    assert_eq!(&frame[5..], &[0x77, 3, 3, 1, 2, 3]);
    assert_eq!(read(&frame), Ok(Some(Received::Message(presence))));
    let preview = Message::Preview {
        claim: dot(0x0b, 2),
        number: 300,
        body: Vec::new(),
    };
    let frame = encode(&preview);
    assert_eq!(frame[4], 8);
    assert_eq!(read(&frame), Ok(Some(Received::Message(preview))));
}

#[test]
fn a_presence_with_bytes_after_its_body_is_malformed() {
    let mut frame = encode(&Message::Presence {
        opening: OpeningId::from_random(1),
        number: 1,
        body: Vec::new(),
    });
    frame.push(0);
    frame[3] += 1;
    assert_eq!(read(&frame), Err(WireError::Malformed));
}

#[test]
fn a_frame_of_a_kind_not_known_is_passed_over_by_its_length() {
    let mut reader = FrameReader::default();
    reader.push(&preamble(&RANDOM));
    reader.preamble().unwrap();
    reader.push(&[0, 0, 0, 3, 200, 7, 7]);
    reader.push(&encode(&Message::Ping));
    assert_eq!(reader.frame(), Ok(Some(Received::Unknown(200))));
    assert_eq!(reader.frame(), Ok(Some(Received::Message(Message::Ping))));
    assert_eq!(reader.frame(), Ok(None));
}

#[test]
fn a_frame_is_read_once_all_of_it_came() {
    let frame = encode(&Message::Hello(hello()));
    let mut reader = FrameReader::default();
    let sent = preamble(&RANDOM);
    for &byte in &sent[..sent.len() - 1] {
        assert_eq!(reader.preamble(), Ok(None));
        reader.push(&[byte]);
    }
    assert_eq!(reader.preamble(), Ok(None));
    reader.push(&[7]);
    assert_eq!(reader.preamble(), Ok(Some(RANDOM)));
    for &byte in &frame[..frame.len() - 1] {
        reader.push(&[byte]);
        assert_eq!(reader.frame(), Ok(None));
    }
    reader.push(&frame[frame.len() - 1..]);
    assert_eq!(reader.frame(), Ok(Some(Received::Message(Message::Hello(hello())))));
}

/// While the major version is 0, a minor one breaks with the one before: 0.1's preamble has no random bytes, and is refused
/// before they are waited for (D3202).
#[test]
fn a_preamble_of_another_version_is_refused_and_one_that_is_not_claudia_is_malformed() {
    for (sent, refused) in [
        (&b"claudia\0\x00\x00\x00\x01"[..], WireError::Version),
        (b"claudia\0\x00\x00\x00\x02", WireError::Version),
        (b"claudia\0\x00\x00\x00\x04", WireError::Version),
        (b"claudia\0\x00\x01\x00\x03", WireError::Version),
        (b"GET / HTTP/1.1\r\n", WireError::Malformed),
    ] {
        let mut reader = FrameReader::default();
        reader.push(sent);
        assert_eq!(reader.preamble(), Err(refused), "{sent:?}");
    }
}

/// Checked from its length, before anything of it is kept (D3163).
#[test]
fn a_frame_longer_than_the_limit_is_refused_from_its_length() {
    let limit = u32::try_from(FRAME_LIMIT).unwrap();
    assert_eq!(read(&(limit + 1).to_be_bytes()), Err(WireError::Limit));
    assert_eq!(read(&limit.to_be_bytes()), Ok(None));
}

#[test]
fn a_sealed_step_larger_than_the_limit_is_refused() {
    let largest = SealedStep {
        id: dot(5, 1),
        bytes: vec![1; SEALED_LIMIT],
    };
    let frame = encode(&Message::Steps(vec![largest.clone()]));
    assert_eq!(read(&frame), Ok(Some(Received::Message(Message::Steps(vec![largest])))));
    let larger = SealedStep {
        id: dot(5, 1),
        bytes: vec![1; SEALED_LIMIT + 1],
    };
    assert_eq!(read(&encode(&Message::Steps(vec![larger]))), Err(WireError::Limit));
}

#[test]
fn a_sealed_lock_entry_larger_than_the_limit_is_refused() {
    let entries = |length| LockEntries {
        entries: vec![claudia_core::storage::SealedLock {
            id: dot(5, 1),
            bytes: vec![1; length],
        }],
        floor: None,
    };
    let largest = entries(SEALED_LIMIT);
    let frame = encode(&Message::Locks(largest.clone()));
    assert_eq!(read(&frame), Ok(Some(Received::Message(Message::Locks(largest)))));
    assert_eq!(
        read(&encode(&Message::Locks(entries(SEALED_LIMIT + 1)))),
        Err(WireError::Limit)
    );
}

#[test]
fn a_frame_whose_message_does_not_fill_it_or_does_not_fit_it_is_malformed() {
    for bytes in [
        &[0, 0, 0, 0][..],
        &[0, 0, 0, 2, 5, 0],
        &[0, 0, 0, 2, 9, 0],
        &[0, 0, 0, 4, 2, 0, 0, 0],
        &[0, 0, 0, 2, 2, 0],
        &[0, 0, 0, 1, 10],
        &[0, 0, 0, 3, 10, 1, 1],
    ] {
        assert_eq!(read(bytes), Err(WireError::Malformed), "{bytes:?}");
    }
}

/// Where the fuzz target `frames` starts from: files that each begin with the size it cuts the rest into.
const CORPUS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fuzz/corpus/frames");

/// The fuzzer finds its way into a kind of message far sooner from one that is whole: a new kind needs one too.
#[test]
fn the_fuzzers_corpus_has_a_message_of_every_kind() {
    let kinds: std::collections::BTreeSet<u8> = std::fs::read_dir(CORPUS)
        .unwrap()
        .map(|file| std::fs::read(file.unwrap().path()).unwrap())
        .filter(|bytes| {
            let mut reader = FrameReader::default();
            reader.push(&preamble(&[7; 32]));
            reader.preamble().unwrap();
            reader.push(&bytes[1..]);
            matches!(reader.frame(), Ok(Some(Received::Message(_))))
        })
        .map(|bytes| bytes[1 + LENGTH])
        .collect();
    let every = Kind::ALL.map(|kind| kind as u8);
    assert_eq!(kinds.into_iter().collect::<Vec<_>>(), every);
}

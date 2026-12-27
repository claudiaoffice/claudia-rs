//! The decoder against random bytes (D3160: "the decoder is fuzzed"; coding standards §7): it never panics, reads only
//! whole frames, and refuses a frame longer than the limit from its length, before its body comes. Until the repository
//! has a fuzzer, these property tests stand in for one.

use proptest::collection::vec;
use proptest::prelude::*;

use super::*;

/// Feeds `bytes` after the preamble to a reader in pieces of the sizes `cuts` gives, reading every frame after each,
/// until the reader refuses one: what it read, and its refusal if any.
fn read_in_pieces(bytes: &[u8], cuts: &[usize]) -> (Vec<Received>, Option<WireError>) {
    let mut reader = FrameReader::default();
    reader.push(&preamble(&[7; 32]));
    assert!(matches!(reader.preamble(), Ok(Some(_))));
    let mut read = Vec::new();
    let mut rest = bytes;
    let mut cuts = cuts.iter().cycle();
    while !rest.is_empty() {
        let size = cuts.next().copied().unwrap_or(1).clamp(1, rest.len());
        let (piece, after) = rest.split_at(size);
        rest = after;
        reader.push(piece);
        loop {
            match reader.frame() {
                Ok(Some(received)) => read.push(received),
                Ok(None) => break,
                Err(error) => return (read, Some(error)),
            }
        }
    }
    (read, None)
}

proptest! {
    #[test]
    fn random_bytes_in_random_pieces_never_panic_the_reader(
        bytes in vec(any::<u8>(), 0..4096),
        cuts in vec(1usize..256, 1..16),
    ) {
        read_in_pieces(&bytes, &cuts);
    }

    #[test]
    fn any_kind_and_body_in_a_frame_is_read_or_refused_never_more(
        kind in any::<u8>(),
        body in vec(any::<u8>(), 0..1024),
        cuts in vec(1usize..64, 1..8),
    ) {
        let length = u32::try_from(body.len() + 1).unwrap();
        let frame = [&length.to_be_bytes()[..], &[kind], &body].concat();
        let (read, refused) = read_in_pieces(&frame, &cuts);
        // One frame: it is read, or refused, and nothing else comes of it.
        prop_assert_eq!(read.len() + usize::from(refused.is_some()), 1);
    }

    #[test]
    fn a_length_over_the_limit_is_refused_before_the_frame_comes(
        over in 1u32..=u32::MAX - u32::try_from(FRAME_LIMIT).unwrap(),
        after in vec(any::<u8>(), 0..64),
    ) {
        let length = u32::try_from(FRAME_LIMIT).unwrap() + over;
        let mut reader = FrameReader::default();
        reader.push(&preamble(&[7; 32]));
        reader.preamble().unwrap();
        reader.push(&length.to_be_bytes());
        prop_assert_eq!(reader.frame(), Err(WireError::Limit));
        reader.push(&after);
        prop_assert_eq!(reader.frame(), Err(WireError::Limit));
    }

    #[test]
    fn steps_and_haves_come_back_as_they_went_in_any_pieces(
        steps in vec((any::<u64>(), 1u64..1000, vec(any::<u8>(), 0..300)), 0..8),
        cuts in vec(1usize..64, 1..8),
    ) {
        let steps: Vec<SealedStep> = steps
            .into_iter()
            .map(|(opening, counter, bytes)| SealedStep {
                id: Dot { opening: claudia_core::replication::OpeningId::from_random(opening), counter },
                bytes,
            })
            .collect();
        let messages = [Message::Steps(steps), Message::CaughtUp, Message::Have(Have::default()), Message::Ping];
        let bytes: Vec<u8> = messages.iter().flat_map(encode).collect();
        let (read, refused) = read_in_pieces(&bytes, &cuts);
        prop_assert_eq!(refused, None);
        let expected: Vec<Received> = messages.into_iter().map(Received::Message).collect();
        prop_assert_eq!(read, expected);
    }
}

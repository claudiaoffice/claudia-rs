//! Who is let in, and what the others are told, over a pipe.

use std::time::Duration;

use tokio::io::{DuplexStream, duplex};
use tokio::time::timeout;

use super::*;
use crate::connection::testing::device_key;
use crate::connection::wire::{FrameReader, WireError};

/// What an older claudia sends as it connects: its preamble, in the clear, and 32 random bytes (D3202).
fn older_preamble() -> Vec<u8> {
    [&b"claudia\0\0\0\0\x02"[..], &[7; 32]].concat()
}

#[tokio::test]
async fn two_devices_are_secure_and_know_each_other() {
    let (ana, ben) = (device_key(1), device_key(2));
    let (one, other) = duplex(1 << 16);
    let (dialled, listened) = tokio::join!(
        as_dialler(NetworkBytes::new(one), &ana),
        as_listener(NetworkBytes::new(other), &ben)
    );
    let (dialled, listened) = (dialled.unwrap(), listened.unwrap());
    assert_eq!((dialled.device, listened.device), (ben.id(), ana.id()));
    assert_eq!(dialled.secret, listened.secret);
}

/// Must not break: E18.9. The key risk of a new protocol: an older claudia is not told why nothing comes, and keeps dialling; or
/// goes on in the clear.
#[tokio::test]
async fn must_not_break_an_older_claudia_that_dials_is_told_the_version_and_nothing_else() {
    let (mut older, ours) = duplex(1 << 16);
    older.write_all(&older_preamble()).await.unwrap();
    let ben = device_key(2);
    let refusing = tokio::spawn(async move { as_listener(NetworkBytes::new(ours), &ben).await.map(drop) });
    let mut told = Vec::new();
    older.read_to_end(&mut told).await.unwrap();
    assert_eq!(told, b"claudia\0\0\x01\0\x01", "claudia 1.1, as an older one reads it");
    // It is let go once it closed, not before: what it was told could get lost.
    tokio::task::yield_now().await;
    assert!(!refusing.is_finished());
    drop(older);
    assert_eq!(refusing.await.unwrap(), Err(Refused::Older));
    assert_eq!(Ended::from(Refused::Older), Ended::Closed(ClosingReason::Version));
}

/// What answers a dialler: writes `answer` at once, and reads on.
async fn dials(answer: &'static [u8]) -> Refused {
    let (one, mut other) = duplex(1 << 16);
    other.write_all(answer).await.unwrap();
    let reads = tokio::spawn(async move {
        let _ = other.read_to_end(&mut Vec::new()).await;
    });
    let refused = as_dialler(NetworkBytes::new(one), &device_key(1)).await.map(drop);
    reads.abort();
    refused.unwrap_err()
}

#[tokio::test]
async fn a_dialler_tells_an_older_claudia_from_what_is_none() {
    assert_eq!(dials(b"claudia\0\0\0\0\x02").await, Refused::Older);
    assert_eq!(dials(b"HTTP/1.1 400 Bad Request\r\n\r\n").await, Refused::NotClaudia);
}

#[tokio::test]
async fn what_ends_or_is_no_claudia_is_refused_without_a_word_in_the_clear() {
    let ben = device_key(2);
    for (said, refused) in [
        (&b""[..], Refused::Broken),
        (b"clau", Refused::Broken),
        (b"GET / HTTP/1.1\r\n\r\n", Refused::NotClaudia),
    ] {
        let (mut other, ours): (DuplexStream, _) = duplex(1 << 16);
        other.write_all(said).await.unwrap();
        other.shutdown().await.unwrap();
        let ended = as_listener(NetworkBytes::new(ours), &ben).await.map(drop);
        assert_eq!(ended, Err(refused), "{said:?}");
        let mut told = Vec::new();
        other.read_to_end(&mut told).await.unwrap();
        assert!(!told.starts_with(b"claudia"), "{told:?}");
    }
}

#[test]
fn each_refusal_ends_the_connection_so_that_the_dialler_waits_as_long_as_it_makes_sense() {
    for (refused, ended) in [
        (Refused::KeyNotProved, Ended::Closed(ClosingReason::NoPlace)),
        (Refused::NotClaudia, Ended::Closed(ClosingReason::Malformed)),
        (Refused::Broken, Ended::Broken),
    ] {
        assert_eq!(Ended::from(refused), ended);
    }
    assert_eq!(Refused::from(NotSecured::KeyNotProved), Refused::KeyNotProved);
}

#[tokio::test]
async fn what_is_said_last_is_read_before_the_stream_goes() {
    let (mut other, ours) = duplex(64);
    other.write_all(&[1; 64]).await.unwrap();
    let saying = tokio::spawn(async move { say_and_let_go(ours, &preamble()).await });
    let mut frames = FrameReader::default();
    let mut said = Vec::new();
    timeout(Duration::from_secs(10), other.read_to_end(&mut said))
        .await
        .unwrap()
        .unwrap();
    frames.push(&said);
    assert_eq!(frames.preamble(), Ok::<_, WireError>(true));
    drop(other);
    assert!(saying.await.unwrap().is_ok());
}

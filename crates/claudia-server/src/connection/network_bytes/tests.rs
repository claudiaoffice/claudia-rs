use tokio::io::{AsyncWriteExt, duplex};

use super::*;

#[tokio::test]
async fn the_preamble_of_an_older_claudia_is_known_and_still_handed_on() {
    let (mut other, ours) = duplex(64);
    other.write_all(b"claudia\0\0\0\0\x02rest").await.unwrap();
    drop(other);
    let mut bytes = NetworkBytes::new(ours);
    let seen = bytes.seen();
    assert!(!seen.began_in_the_clear());
    assert!(bytes.is_in_the_clear().await.unwrap());
    assert!(seen.began_in_the_clear());
    // In pieces smaller than what was read ahead.
    let mut read = [0; 3];
    bytes.read_exact(&mut read).await.unwrap();
    assert_eq!(&read, b"cla");
    let mut rest = Vec::new();
    bytes.read_to_end(&mut rest).await.unwrap();
    assert_eq!(rest, b"udia\0\0\0\0\x02rest");
}

#[tokio::test]
async fn whatever_else_comes_first_is_no_older_claudia_as_soon_as_that_is_clear() {
    for other_bytes in [&[0x16_u8][..], b"GET / HTTP/1.1", b"claudio\0", b"claudia."] {
        // Kept open: nothing more is waited for.
        let (mut other, ours) = duplex(64);
        other.write_all(other_bytes).await.unwrap();
        let mut bytes = NetworkBytes::new(ours);
        assert!(!bytes.is_in_the_clear().await.unwrap());
        assert!(!bytes.seen().began_in_the_clear());
        let mut read = vec![0; other_bytes.len()];
        bytes.read_exact(&mut read).await.unwrap();
        assert_eq!(read, other_bytes);
    }
    let (other, ours) = duplex(64);
    drop(other);
    assert!(NetworkBytes::new(ours).is_in_the_clear().await.is_err());
}

/// A dialler reads no byte ahead: TLS does, in pieces of any size.
#[tokio::test]
async fn the_first_bytes_tell_an_older_claudia_whoever_reads_them() {
    let (mut other, ours) = duplex(64);
    let mut bytes = NetworkBytes::new(ours);
    let seen = bytes.seen();
    for (piece, known) in [(&b"clau"[..], false), (b"dia\0\0", true), (b"claudia\0", true)] {
        other.write_all(piece).await.unwrap();
        bytes.read_exact(&mut vec![0; piece.len()]).await.unwrap();
        assert_eq!(seen.began_in_the_clear(), known);
    }
}

#[tokio::test(start_paused = true)]
async fn each_way_is_timed_by_its_own_last_byte() {
    let (mut other, ours) = duplex(4);
    let mut bytes = NetworkBytes::new(ours);
    let seen = bytes.seen();
    let opened = Instant::now();
    assert_eq!((seen.came(), seen.went()), (opened, opened));
    let second = std::time::Duration::from_secs(1);
    tokio::time::advance(second).await;
    other.write_all(b"a").await.unwrap();
    bytes.read_u8().await.unwrap();
    assert_eq!((seen.came(), seen.went()), (opened + second, opened));
    tokio::time::advance(second).await;
    bytes.write_all(b"abcd").await.unwrap();
    assert_eq!((seen.came(), seen.went()), (opened + second, opened + 2 * second));
    tokio::time::advance(second).await;
    // The other end takes nothing more, and an end of the stream is no byte.
    assert!(tokio::time::timeout(second, bytes.write_u8(1)).await.is_err());
    assert_eq!(bytes.write(b"").await.unwrap_or(0), 0);
    drop(other);
    assert!(bytes.read_u8().await.is_err());
    assert_eq!((seen.came(), seen.went()), (opened + second, opened + 2 * second));
}

/// A socket holds nothing back, but what carries a connection may.
#[tokio::test]
async fn flushing_reaches_the_stream_beneath() {
    let (mut other, ours) = duplex(64);
    let mut bytes = NetworkBytes::new(tokio::io::BufWriter::new(ours));
    bytes.write_all(b"ping").await.unwrap();
    bytes.flush().await.unwrap();
    let mut came = [0; 4];
    let read = tokio::time::timeout(std::time::Duration::from_secs(5), other.read_exact(&mut came)).await;
    assert!(read.is_ok(), "it was held back");
    assert_eq!(&came, b"ping");
}

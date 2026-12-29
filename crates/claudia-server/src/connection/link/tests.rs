//! On a stream in memory, with the clock paused: the times are D3164's.

use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};
use tokio::time::advance;

use super::*;
use crate::connection::network_bytes::NetworkBytes;
use crate::connection::wire::preamble;

/// The incoming half of `stream`, with nothing between it and the network.
fn incoming_of<S: AsyncRead + Unpin>(stream: S) -> Incoming<NetworkBytes<S>> {
    let bytes = NetworkBytes::new(stream);
    let seen = bytes.seen();
    Incoming::new(bytes, seen)
}

/// Writes what `queued` holds to `stream`, with nothing between it and the network.
async fn write_to<S: AsyncWrite + Unpin>(stream: S, queued: mpsc::Receiver<Vec<u8>>) -> Result<(), Ended> {
    let bytes = NetworkBytes::new(stream);
    let seen = bytes.seen();
    write_queued(bytes, seen, queued).await
}

/// Lets every task that can run, run, without the paused clock moving.
async fn settle() {
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_ping_goes_out_after_a_second_without_sending_and_not_before() {
    let (ours, mut theirs) = duplex(1024);
    let (queue, queued) = mpsc::channel(4);
    tokio::spawn(write_to(ours, queued));
    queue.send(encode(&Message::CaughtUp)).await.unwrap();
    let mut came = [0; 5];
    theirs.read_exact(&mut came).await.unwrap();
    assert_eq!(came, encode(&Message::CaughtUp)[..]);
    advance(PING_AFTER.checked_sub(Duration::from_millis(1)).unwrap()).await;
    settle().await;
    let mut nothing = [0; 1];
    assert!(timeout(Duration::ZERO, theirs.read(&mut nothing)).await.is_err());
    advance(Duration::from_millis(1)).await;
    theirs.read_exact(&mut came).await.unwrap();
    assert_eq!(came, encode(&Message::Ping)[..]);
    drop(queue);
}

#[tokio::test(start_paused = true)]
async fn the_writer_shuts_down_once_its_queue_is_closed_and_written() {
    let (ours, mut theirs) = duplex(1024);
    let (queue, queued) = mpsc::channel(4);
    let writing = tokio::spawn(write_to(ours, queued));
    queue
        .send(encode(&Message::Closing(ClosingReason::Stopping)))
        .await
        .unwrap();
    drop(queue);
    let mut came = Vec::new();
    theirs.read_to_end(&mut came).await.unwrap();
    assert_eq!(came, encode(&Message::Closing(ClosingReason::Stopping)));
    assert_eq!(writing.await.unwrap(), Ok(()));
}

#[tokio::test(start_paused = true)]
async fn writing_that_makes_no_progress_for_3_seconds_is_quiet() {
    let (ours, _theirs) = duplex(8);
    let (queue, queued) = mpsc::channel(4);
    let writing = tokio::spawn(write_to(ours, queued));
    queue.send(vec![0; 64]).await.unwrap();
    assert_eq!(writing.await.unwrap(), Err(Ended::Closed(ClosingReason::Quiet)));
}

#[tokio::test(start_paused = true)]
async fn writing_to_a_stream_that_went_is_broken() {
    let (ours, theirs) = duplex(8);
    drop(theirs);
    let (queue, queued) = mpsc::channel(4);
    let writing = tokio::spawn(write_to(ours, queued));
    queue.send(vec![0; 4]).await.unwrap();
    assert_eq!(writing.await.unwrap(), Err(Ended::Broken));
}

#[tokio::test(start_paused = true)]
async fn a_connection_on_which_no_byte_came_for_3_seconds_is_quiet() {
    let (ours, _theirs) = duplex(64);
    let mut incoming = incoming_of(ours);
    let started = Instant::now();
    assert_eq!(incoming.preamble().await, Err(Ended::Closed(ClosingReason::Quiet)));
    assert_eq!(started.elapsed(), QUIET_AFTER);
}

/// Bytes count, not whole frames (D3164): a frame that comes a byte a second keeps its connection.
#[tokio::test(start_paused = true)]
async fn a_frame_that_comes_slowly_keeps_its_connection() {
    let (ours, mut theirs) = duplex(64);
    let mut incoming = incoming_of(ours);
    tokio::spawn(async move {
        theirs.write_all(&preamble()).await.unwrap();
        for byte in encode(&Message::CaughtUp) {
            tokio::time::sleep(QUIET_AFTER.checked_sub(Duration::from_millis(1)).unwrap()).await;
            theirs.write_all(&[byte]).await.unwrap();
        }
        // Kept open until the test ends.
        std::future::pending::<()>().await;
    });
    assert_eq!(incoming.preamble().await, Ok(()));
    assert_eq!(incoming.next().await, Ok(Received::Message(Message::CaughtUp)));
}

#[tokio::test(start_paused = true)]
async fn bytes_that_waited_while_this_end_was_busy_are_read_and_are_not_quiet() {
    let (ours, mut theirs) = duplex(64);
    let mut incoming = incoming_of(ours);
    theirs.write_all(&preamble()).await.unwrap();
    advance(QUIET_AFTER * 2).await;
    assert_eq!(incoming.preamble().await, Ok(()));
}

#[tokio::test(start_paused = true)]
async fn a_next_frame_cancelled_keeps_what_came_and_the_quiet_time() {
    let (ours, mut theirs) = duplex(64);
    let mut incoming = incoming_of(ours);
    theirs.write_all(&preamble()).await.unwrap();
    incoming.preamble().await.unwrap();
    let frame = encode(&Message::CaughtUp);
    theirs.write_all(&frame[..2]).await.unwrap();
    for _ in 0..3 {
        // Cancelled before the frame is whole, as a `select!` does when an event comes.
        assert!(timeout(QUIET_AFTER / 4, incoming.next()).await.is_err());
    }
    assert_eq!(incoming.next().await, Err(Ended::Closed(ClosingReason::Quiet)));
    let (ours, mut theirs) = duplex(64);
    let mut incoming = incoming_of(ours);
    theirs.write_all(&preamble()).await.unwrap();
    incoming.preamble().await.unwrap();
    theirs.write_all(&frame[..2]).await.unwrap();
    assert!(timeout(QUIET_AFTER / 4, incoming.next()).await.is_err());
    theirs.write_all(&frame[2..]).await.unwrap();
    assert_eq!(incoming.next().await, Ok(Received::Message(Message::CaughtUp)));
}

#[tokio::test(start_paused = true)]
async fn a_stream_that_ends_is_broken_and_bytes_that_break_a_limit_close_with_its_reason() {
    let (ours, theirs) = duplex(64);
    drop(theirs);
    assert_eq!(incoming_of(ours).preamble().await, Err(Ended::Broken));
    let (ours, mut theirs) = duplex(64);
    theirs.write_all(b"GET / HTTP/1.1\r\n").await.unwrap();
    assert_eq!(
        incoming_of(ours).preamble().await,
        Err(Ended::Closed(ClosingReason::Malformed))
    );
    let (ours, mut theirs) = duplex(64);
    let mut incoming = incoming_of(ours);
    theirs.write_all(&preamble()).await.unwrap();
    theirs.write_all(&[0xff; 4]).await.unwrap();
    incoming.preamble().await.unwrap();
    assert_eq!(incoming.next().await, Err(Ended::Closed(ClosingReason::Limit)));
}

/// A writer whose shutdown hangs, or fails.
struct Shutting(Option<std::io::ErrorKind>);

impl tokio::io::AsyncWrite for Shutting {
    fn poll_write(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
        bytes: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        std::task::Poll::Ready(Ok(bytes.len()))
    }

    fn poll_flush(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn poll_shutdown(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        match self.0 {
            Some(kind) => std::task::Poll::Ready(Err(kind.into())),
            None => std::task::Poll::Pending,
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_writer_whose_shutdown_hangs_is_quiet_and_one_whose_shutdown_fails_is_broken() {
    let (_, closed) = mpsc::channel::<Vec<u8>>(1);
    assert_eq!(
        write_to(Shutting(None), closed).await,
        Err(Ended::Closed(ClosingReason::Quiet))
    );
    let (_, closed) = mpsc::channel::<Vec<u8>>(1);
    assert_eq!(
        write_to(Shutting(Some(std::io::ErrorKind::BrokenPipe)), closed).await,
        Err(Ended::Broken)
    );
}

/// Passes on what `from` gives to `to`, a byte whenever `every` went by: a slow network.
async fn slowly(mut from: tokio::io::DuplexStream, mut to: tokio::io::DuplexStream, every: Duration) {
    while let Ok(byte) = from.read_u8().await {
        tokio::time::sleep(every).await;
        if to.write_u8(byte).await.is_err() {
            return;
        }
    }
}

/// Must not break: E18.9. The key risk of TLS around the frames: it hands nothing on until a whole record came, and a slow
/// network looks like one that is gone (D3164).
#[tokio::test(start_paused = true)]
async fn must_not_break_a_record_of_tls_that_takes_long_keeps_its_connection_at_both_ends() {
    use crate::connection::testing::{PlayedEnd, device_key};
    use crate::connection::wire::ConnectionEnd;
    let (ours, near) = duplex(1 << 16);
    let (far, theirs) = duplex(1 << 16);
    let (mut from_near, mut to_near) = tokio::io::split(near);
    let (mut from_far, mut to_far) = tokio::io::split(far);
    // Fast for the handshake: then every byte takes most of a second.
    let slow = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let is_slow = std::sync::Arc::clone(&slow);
    tokio::spawn(async move {
        while let Ok(byte) = from_near.read_u8().await {
            if is_slow.load(std::sync::atomic::Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(900)).await;
            }
            to_far.write_u8(byte).await.unwrap();
        }
    });
    tokio::spawn(async move {
        let _ = tokio::io::copy(&mut from_far, &mut to_near).await;
    });
    let (one, other) = (device_key(1), device_key(2));
    let (mut dialled, mut listened) = tokio::join!(
        PlayedEnd::meet(ours, ConnectionEnd::Dialler, &one),
        PlayedEnd::meet(theirs, ConnectionEnd::Listener, &other)
    );
    slow.store(true, std::sync::atomic::Ordering::Relaxed);
    let started = Instant::now();
    dialled.writer.write_all(&encode(&Message::CaughtUp)).await.unwrap();
    dialled.writer.flush().await.unwrap();
    assert_eq!(listened.incoming.next().await, Ok(Received::Message(Message::CaughtUp)));
    assert!(started.elapsed() > 5 * QUIET_AFTER, "{:?}", started.elapsed());
}

/// The same for writing: what TLS holds back goes out byte by byte, and each counts.
#[tokio::test(start_paused = true)]
async fn writing_that_goes_out_slowly_keeps_its_connection() {
    let (ours, near) = duplex(1);
    let (far, mut theirs) = duplex(1);
    tokio::spawn(slowly(near, far, Duration::from_secs(2)));
    let (queue, queued) = mpsc::channel(4);
    let writing = tokio::spawn(write_to(ours, queued));
    queue.send(vec![7; 20]).await.unwrap();
    drop(queue);
    let mut came = Vec::new();
    theirs.read_to_end(&mut came).await.unwrap();
    assert_eq!(came, [7; 20]);
    assert_eq!(writing.await.unwrap(), Ok(()));
}

//! On a stream in memory, with the clock paused: the times are D3164's.

use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};
use tokio::time::advance;

use super::*;
use crate::connection::wire::preamble;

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
    tokio::spawn(write_queued(ours, queued));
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
    let writing = tokio::spawn(write_queued(ours, queued));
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
    let writing = tokio::spawn(write_queued(ours, queued));
    queue.send(vec![0; 64]).await.unwrap();
    assert_eq!(writing.await.unwrap(), Err(Ended::Closed(ClosingReason::Quiet)));
}

#[tokio::test(start_paused = true)]
async fn writing_to_a_stream_that_went_is_broken() {
    let (ours, theirs) = duplex(8);
    drop(theirs);
    let (queue, queued) = mpsc::channel(4);
    let writing = tokio::spawn(write_queued(ours, queued));
    queue.send(vec![0; 4]).await.unwrap();
    assert_eq!(writing.await.unwrap(), Err(Ended::Broken));
}

#[tokio::test(start_paused = true)]
async fn a_connection_on_which_no_byte_came_for_3_seconds_is_quiet() {
    let (ours, _theirs) = duplex(64);
    let mut incoming = Incoming::new(ours);
    let started = Instant::now();
    assert_eq!(incoming.preamble().await, Err(Ended::Closed(ClosingReason::Quiet)));
    assert_eq!(started.elapsed(), QUIET_AFTER);
}

/// Bytes count, not whole frames (D3164): a frame that comes a byte a second keeps its connection.
#[tokio::test(start_paused = true)]
async fn a_frame_that_comes_slowly_keeps_its_connection() {
    let (ours, mut theirs) = duplex(64);
    let mut incoming = Incoming::new(ours);
    tokio::spawn(async move {
        theirs.write_all(&preamble(&[7; 32])).await.unwrap();
        for byte in encode(&Message::CaughtUp) {
            tokio::time::sleep(QUIET_AFTER.checked_sub(Duration::from_millis(1)).unwrap()).await;
            theirs.write_all(&[byte]).await.unwrap();
        }
        // Kept open until the test ends.
        std::future::pending::<()>().await;
    });
    assert_eq!(incoming.preamble().await, Ok([7; 32]));
    assert_eq!(incoming.next().await, Ok(Received::Message(Message::CaughtUp)));
}

#[tokio::test(start_paused = true)]
async fn bytes_that_waited_while_this_end_was_busy_are_read_and_are_not_quiet() {
    let (ours, mut theirs) = duplex(64);
    let mut incoming = Incoming::new(ours);
    theirs.write_all(&preamble(&[7; 32])).await.unwrap();
    advance(QUIET_AFTER * 2).await;
    assert_eq!(incoming.preamble().await, Ok([7; 32]));
}

#[tokio::test(start_paused = true)]
async fn a_next_frame_cancelled_keeps_what_came_and_the_quiet_time() {
    let (ours, mut theirs) = duplex(64);
    let mut incoming = Incoming::new(ours);
    theirs.write_all(&preamble(&[7; 32])).await.unwrap();
    incoming.preamble().await.unwrap();
    let frame = encode(&Message::CaughtUp);
    theirs.write_all(&frame[..2]).await.unwrap();
    for _ in 0..3 {
        // Cancelled before the frame is whole, as a `select!` does when an event comes.
        assert!(timeout(QUIET_AFTER / 4, incoming.next()).await.is_err());
    }
    assert_eq!(incoming.next().await, Err(Ended::Closed(ClosingReason::Quiet)));
    let (ours, mut theirs) = duplex(64);
    let mut incoming = Incoming::new(ours);
    theirs.write_all(&preamble(&[7; 32])).await.unwrap();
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
    assert_eq!(Incoming::new(ours).preamble().await, Err(Ended::Broken));
    let (ours, mut theirs) = duplex(64);
    theirs.write_all(b"GET / HTTP/1.1\r\n").await.unwrap();
    assert_eq!(
        Incoming::new(ours).preamble().await,
        Err(Ended::Closed(ClosingReason::Malformed))
    );
    let (ours, mut theirs) = duplex(64);
    let mut incoming = Incoming::new(ours);
    theirs.write_all(&preamble(&[7; 32])).await.unwrap();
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
        write_queued(Shutting(None), closed).await,
        Err(Ended::Closed(ClosingReason::Quiet))
    );
    let (_, closed) = mpsc::channel::<Vec<u8>>(1);
    assert_eq!(
        write_queued(Shutting(Some(std::io::ErrorKind::BrokenPipe)), closed).await,
        Err(Ended::Broken)
    );
}

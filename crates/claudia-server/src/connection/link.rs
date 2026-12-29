//! The two halves of a connection's byte stream (D3164): the incoming half reads frames, and notices a connection on
//! which no byte came for [`QUIET_AFTER`]; the outgoing half writes what is queued, sends a ping after
//! [`PING_AFTER`] without sending, and notices writing that made no progress for [`QUIET_AFTER`]. Neither waits for
//! the document host. Bytes count, not whole frames, nor TLS's records, so a long frame on a slow network keeps its
//! connection.

use std::future::Future;
use std::io;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep_until, timeout};

use super::network_bytes::SeenBytes;
use super::wire::{ClosingReason, FRAME_LIMIT, FrameReader, Message, Received, WireError, encode};

/// An end sends a ping when it has sent nothing for this long (D3164).
pub const PING_AFTER: Duration = Duration::from_secs(1);

/// An end closes a connection on which no byte came, or whose writing made no progress, for this long (D3164).
pub const QUIET_AFTER: Duration = Duration::from_secs(3);

/// How many bytes one read takes at most, 64 KiB: any size reads every frame, a larger one in fewer reads.
const READ_BYTES: usize = 0x1_0000;

/// How a connection ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// This end closed it, for the reason it sent.
    Closed(ClosingReason),
    /// The other end closed it, for the reason it sent.
    ClosedByOther(ClosingReason),
    /// The bytes stopped: the other end went, or the network broke.
    Broken,
    /// The document host dropped it, as it fell behind (D3081), or could not read its store: the dialler connects
    /// again and catches up.
    Dropped,
}

impl From<WireError> for Ended {
    fn from(error: WireError) -> Self {
        Self::Closed(match error {
            WireError::Limit => ClosingReason::Limit,
            WireError::Malformed => ClosingReason::Malformed,
            WireError::Version => ClosingReason::Version,
        })
    }
}

/// The incoming half: the bytes read, as frames.
pub(super) struct Incoming<R> {
    reader: R,
    frames: FrameReader,
    /// Where a read puts its bytes.
    bytes: Vec<u8>,
    /// The bytes under TLS.
    seen: Arc<SeenBytes>,
}

impl<R: AsyncRead + Unpin> Incoming<R> {
    /// The incoming half of `reader`, whose bytes on the network are `seen`.
    pub(super) fn new(reader: R, seen: Arc<SeenBytes>) -> Self {
        Self {
            reader,
            frames: FrameReader::default(),
            bytes: vec![0; READ_BYTES],
            seen,
        }
    }

    /// Reads the other end's preamble.
    ///
    /// # Errors
    ///
    /// How the connection ended, as when the bytes are no claudia preamble, or one of another version.
    pub(super) async fn preamble(&mut self) -> Result<(), Ended> {
        while !self.frames.preamble()? {
            self.fill().await?;
        }
        Ok(())
    }

    /// The next frame. Safe to cancel, as in a `select!`: what came stays, and the time of the last byte too.
    ///
    /// # Errors
    ///
    /// How the connection ended, as when a frame broke a limit.
    pub(super) async fn next(&mut self) -> Result<Received, Ended> {
        self.next_within(FRAME_LIMIT).await
    }

    /// As [`next`](Self::next), for a frame of at most `limit` bytes.
    ///
    /// # Errors
    ///
    /// As [`next`](Self::next).
    pub(super) async fn next_within(&mut self, limit: usize) -> Result<Received, Ended> {
        loop {
            if let Some(received) = self.frames.frame_within(limit)? {
                return Ok(received);
            }
            self.fill().await?;
        }
    }

    /// Reads what came, or waits for it until no byte came for [`QUIET_AFTER`]. Bytes already waiting are read
    /// first, also past that time, as when this end was busy and not reading.
    async fn fill(&mut self) -> Result<(), Ended> {
        let read = {
            let mut reading = pin!(self.reader.read(&mut self.bytes));
            loop {
                let quiet_at = self.seen.came() + QUIET_AFTER;
                tokio::select! {
                    biased;
                    read = &mut reading => break read,
                    () = sleep_until(quiet_at) => {}
                }
                // Bytes that are not a whole record yet came meanwhile, or none.
                if self.seen.came() + QUIET_AFTER <= quiet_at {
                    return Err(Ended::Closed(ClosingReason::Quiet));
                }
            }
        };
        match read {
            Ok(0) | Err(_) => Err(Ended::Broken),
            Ok(count) => {
                self.frames.push(&self.bytes[..count]);
                Ok(())
            }
        }
    }
}

/// Writes what `queue` holds to `writer`, whose bytes on the network are `seen`: each item bytes as they go inside TLS, and
/// a ping whenever nothing was sent for [`PING_AFTER`]; once the queue is closed and empty, shuts the writer down.
///
/// # Errors
///
/// How the connection ended: writing failed, or made no progress for [`QUIET_AFTER`].
pub(super) async fn write_queued<W: AsyncWrite + Unpin>(
    mut writer: W,
    seen: Arc<SeenBytes>,
    mut queue: mpsc::Receiver<Vec<u8>>,
) -> Result<(), Ended> {
    loop {
        let bytes = match timeout(PING_AFTER, queue.recv()).await {
            Ok(Some(bytes)) => bytes,
            Ok(None) => break,
            Err(_) => encode(&Message::Ping),
        };
        let written = async {
            writer.write_all(&bytes).await?;
            // TLS keeps what the network did not take at once.
            writer.flush().await
        };
        progressing(&seen, written).await?;
    }
    progressing(&seen, writer.shutdown()).await
}

/// Completes `writing`, as long as it brings a byte onto the network within each [`QUIET_AFTER`].
async fn progressing(seen: &SeenBytes, writing: impl Future<Output = io::Result<()>>) -> Result<(), Ended> {
    let mut writing = pin!(writing);
    let mut quiet_at = Instant::now() + QUIET_AFTER;
    loop {
        tokio::select! {
            biased;
            written = &mut writing => return written.map_err(|_| Ended::Broken),
            () = sleep_until(quiet_at) => {}
        }
        let next = seen.went() + QUIET_AFTER;
        if next <= quiet_at {
            return Err(Ended::Closed(ClosingReason::Quiet));
        }
        quiet_at = next;
    }
}

#[cfg(test)]
mod tests;

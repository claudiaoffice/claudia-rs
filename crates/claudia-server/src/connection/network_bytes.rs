//! The bytes of a connection as the network carries them, under TLS. TLS hands nothing on until a whole record of up to
//! 16 KiB came, so whether a connection is quiet (D3164) is seen here, where every byte counts.

use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, ready};

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, ReadBuf};
use tokio::time::Instant;

use super::wire::MAGIC;

/// What was seen of a connection's bytes on the network, for whoever no longer has the stream itself.
#[derive(Debug)]
pub(super) struct SeenBytes {
    came: Mutex<Instant>,
    went: Mutex<Instant>,
    in_the_clear: AtomicBool,
}

impl SeenBytes {
    /// Whether what came first is the preamble of a claudia that speaks in the clear, as those before 1.0 did.
    pub(super) fn began_in_the_clear(&self) -> bool {
        self.in_the_clear.load(Ordering::Relaxed)
    }

    /// When the last byte came, or the connection opened.
    pub(super) fn came(&self) -> Instant {
        *self.came.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// When the last byte went, or the connection opened.
    pub(super) fn went(&self) -> Instant {
        *self.went.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn now(last: &Mutex<Instant>) {
    *last.lock().unwrap_or_else(PoisonError::into_inner) = Instant::now();
}

/// A stream that says when bytes last went by, and whether an older claudia is at the other end.
#[derive(Debug)]
pub(super) struct NetworkBytes<S> {
    stream: S,
    seen: Arc<SeenBytes>,
    /// The first bytes that came, at most as many as [`MAGIC`] has.
    first: Vec<u8>,
    /// How many of `first` are still to be handed on, at its end: read ahead by [`is_in_the_clear`](Self::is_in_the_clear).
    ahead: usize,
}

impl<S> NetworkBytes<S> {
    /// Of `stream`, which opened just now.
    pub(super) fn new(stream: S) -> Self {
        let opened = Instant::now();
        Self {
            stream,
            seen: Arc::new(SeenBytes {
                came: Mutex::new(opened),
                went: Mutex::new(opened),
                in_the_clear: AtomicBool::new(false),
            }),
            first: Vec::with_capacity(MAGIC.len()),
            ahead: 0,
        }
    }

    /// What is seen of its bytes, from now on.
    pub(super) fn seen(&self) -> Arc<SeenBytes> {
        Arc::clone(&self.seen)
    }
}

impl<S: AsyncRead + Unpin> NetworkBytes<S> {
    /// Waits for the first bytes: whether they are the preamble of a claudia that speaks in the clear. Whoever reads next
    /// gets them all the same.
    ///
    /// # Errors
    ///
    /// When the stream ends or breaks before that is clear.
    pub(super) async fn is_in_the_clear(&mut self) -> io::Result<bool> {
        let mut first = Vec::with_capacity(MAGIC.len());
        while first.len() < MAGIC.len() && MAGIC.starts_with(&first) {
            first.push(self.read_u8().await?);
        }
        self.ahead = first.len();
        Ok(self.seen.began_in_the_clear())
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for NetworkBytes<S> {
    fn poll_read(mut self: Pin<&mut Self>, context: &mut Context<'_>, into: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        if self.ahead > 0 {
            let from = self.first.len() - self.ahead;
            let count = self.ahead.min(into.remaining());
            into.put_slice(&self.first[from..from + count]);
            self.ahead -= count;
            return Poll::Ready(Ok(()));
        }
        let before = into.filled().len();
        ready!(Pin::new(&mut self.stream).poll_read(context, into))?;
        let came = &into.filled()[before..];
        if !came.is_empty() {
            now(&self.seen.came);
            let lacking = MAGIC.len() - self.first.len();
            if lacking > 0 {
                self.first.extend(came.iter().take(lacking));
                self.seen.in_the_clear.store(self.first == MAGIC, Ordering::Relaxed);
            }
        }
        Poll::Ready(Ok(()))
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for NetworkBytes<S> {
    fn poll_write(mut self: Pin<&mut Self>, context: &mut Context<'_>, bytes: &[u8]) -> Poll<io::Result<usize>> {
        let went = ready!(Pin::new(&mut self.stream).poll_write(context, bytes))?;
        if went > 0 {
            now(&self.seen.went);
        }
        Poll::Ready(Ok(went))
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(context)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(context)
    }
}

#[cfg(test)]
mod tests;

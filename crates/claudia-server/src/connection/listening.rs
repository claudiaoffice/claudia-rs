//! The listener for devices (D3161, D3186, D3213): takes every connection another device opens, as many as its caps allow,
//! and refuses the others.

use std::sync::Arc;
use std::time::Duration;

use claudia_core::storage::Store;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep, timeout};

use super::caps::{Admissions, ListenerCaps};
use super::dialling::{DIAL_AGAIN_AFTER, connect};
use super::exchange::{Side, ThisEnd};
use super::wire::{CONNECTION_RANDOM, ClosingReason, Message, encode, preamble};

/// How many refused connections the listener sends the closing "limit" at once (D3186).
const REFUSING_AT_ONCE: usize = 8;

/// A refused connection is dropped this long after it was taken, at the latest (D3186).
const REFUSAL_WITHIN: Duration = Duration::from_secs(1);

/// Refusals, and connections that could not be taken, are said in the log at most this often, so that a flood of connections
/// does not fill it.
const SAY_REFUSALS_EVERY: Duration = Duration::from_secs(60);

/// Takes every connection that comes on `listener`, each in a task of its own, until it is dropped; refuses one over
/// `caps`.
pub(super) async fn listen<S>(this: Arc<ThisEnd<S>>, listener: TcpListener, caps: ListenerCaps)
where
    S: Store + Send + Sync + 'static,
    S::Error: Send + Sync + 'static,
{
    // Dropped with the listener's task, which closes every connection it took.
    let mut connections = JoinSet::new();
    let admissions = Admissions::new(caps);
    let refusing = Arc::new(Semaphore::new(REFUSING_AT_ONCE));
    let mut refusals = Refusals::default();
    let mut not_taken = Refusals::default();
    loop {
        while connections.try_join_next().is_some() {}
        let (stream, address) = match listener.accept().await {
            Ok(taken) => taken,
            // The other end is gone already: the next one waits for nobody.
            Err(error) if is_of_the_connection(&error) => continue,
            Err(error) => {
                // As when the program has no file handle left: said, and tried again after a while. Until then the system keeps
                // those that come.
                if let Some(count) = not_taken.one_more(Instant::now()) {
                    tracing::warn!(%error, count, "connections from other devices could not be taken");
                }
                sleep(DIAL_AGAIN_AFTER).await;
                continue;
            }
        };
        let Some(admitted) = admissions.admit(address.ip().to_canonical()) else {
            if let Some(count) = refusals.one_more(Instant::now()) {
                tracing::warn!(%address, count, cap = caps.open(), "connections from other devices were refused: as many as the cap are open");
            }
            // Over this many at once, a connection is dropped without the closing.
            if let Ok(room) = Arc::clone(&refusing).try_acquire_owned() {
                connections.spawn(async move {
                    refuse(stream).await;
                    drop(room);
                });
            }
            continue;
        };
        let this = Arc::clone(&this);
        connections.spawn(async move {
            let side = Side::Listener {
                in_hello: admitted.in_hello,
            };
            let ended = connect(stream, &this, side).await;
            // Not above debug: whoever reaches the listener could fill the log.
            tracing::debug!(?ended, "a connection another device opened has ended");
            // Open until here.
            drop(admitted.open);
        });
    }
}

/// Whether `error`, met as a connection was taken, is that connection's own, and not the listener's.
fn is_of_the_connection(error: &std::io::Error) -> bool {
    use std::io::ErrorKind::{ConnectionAborted, ConnectionRefused, ConnectionReset};
    matches!(error.kind(), ConnectionAborted | ConnectionRefused | ConnectionReset)
}

/// The refusals not said yet, and when they were last said.
#[derive(Debug, Default)]
struct Refusals {
    unsaid: u64,
    said_at: Option<Instant>,
}

impl Refusals {
    /// Counts one more, at `now`: how many there were since they were last said, if it is time to say so again.
    fn one_more(&mut self, now: Instant) -> Option<u64> {
        self.unsaid += 1;
        if self.said_at.is_some_and(|at| now < at + SAY_REFUSALS_EVERY) {
            return None;
        }
        self.said_at = Some(now);
        Some(std::mem::take(&mut self.unsaid))
    }
}

/// Refuses the connection on `stream` (D3186): sends the preamble and the closing "limit", so that a dialler waits its
/// longest before it dials again (D3164), and reads what the other end sends until it closes, all within
/// [`REFUSAL_WITHIN`]. Dropping a connection with bytes unread resets it, and the other end may lose the closing.
async fn refuse(mut stream: TcpStream) {
    // Its random bytes name nothing, as no hello follows.
    let mut refusal = preamble(&[0; CONNECTION_RANDOM]);
    refusal.extend(encode(&Message::Closing(ClosingReason::Limit)));
    let refused = async {
        stream.write_all(&refusal).await?;
        stream.shutdown().await?;
        let mut unread = [0; 1024];
        while stream.read(&mut unread).await? > 0 {}
        Ok::<_, std::io::Error>(())
    };
    // Whatever went wrong, the connection is dropped all the same.
    let _ = timeout(REFUSAL_WITHIN, refused).await;
}

#[cfg(test)]
mod tests;

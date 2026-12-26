//! The listener and the diallers (D3161, D3164): the listener takes every connection another device opens under its
//! caps (D3186) and routes it by the document its hello names; one dialler per document and device address keeps one connection open,
//! dialling again when it closes: at once, after a random wait of up to a quarter of a second, then every second with
//! a random quarter either way, each attempt giving up after a second; 30 s after a closing that will not change soon;
//! never again after reaching itself.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use claudia_core::replication::Dot;
use claudia_core::storage::Store;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Semaphore, mpsc, watch};
use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};
use tracing::Instrument;

use super::caps::{Admissions, CapReached, ListenerCaps};
use super::exchange::{Side, run};
use super::kept::{KeptConnections, KeptCounts};
use super::link::Ended;
use super::wire::{CONNECTION_RANDOM, ClosingReason, DeviceId, Message, encode, preamble};
use crate::Error;
use crate::documents::Documents;
use crate::program::DocumentId;
use crate::program::random;

/// An attempt to dial gives up after this long without an answer (D3164).
pub(super) const ATTEMPT_WITHIN: Duration = Duration::from_secs(1);

/// A dialler dials again this long after an attempt failed, a random quarter either way (D3164).
pub(super) const DIAL_AGAIN_AFTER: Duration = Duration::from_secs(1);

/// A dialler dials again within this long after a connection closed, at random (D3164).
pub(super) const DIAL_AT_ONCE_WITHIN: Duration = Duration::from_millis(250);

/// A dialler waits this long after a closing that will not change soon: "limit", "malformed", "not here", "step
/// format", or another version (D3164).
pub(super) const WAIT_AFTER_REFUSAL: Duration = Duration::from_secs(30);

/// How many refused connections the listener sends the closing "limit" at once (D3186).
const REFUSING_AT_ONCE: usize = 8;

/// A refused connection is dropped this long after it was taken, at the latest (D3186).
const REFUSAL_WITHIN: Duration = Duration::from_secs(1);

/// The connections of a program's documents to other devices: its listener and its diallers. Dropping it closes
/// every connection and stops dialling.
#[derive(Debug)]
pub struct Connections {
    address: SocketAddr,
    kept: Arc<KeptConnections>,
    /// The listener and the diallers, kept for their end: dropping the set aborts them, and so every connection.
    _tasks: JoinSet<()>,
}

impl Connections {
    /// Takes the connections other devices open on `listener`, as many as `caps` allows (D3186), and dials each of
    /// `devices`, addresses as `host:port`, for every document opened in this run, and for each one opened from now
    /// on, as one created while the program runs (Taiga #1132). `device` is this device's id, which its
    /// hellos say.
    ///
    /// # Errors
    ///
    /// When the listener's address cannot be read.
    pub fn start<S>(
        documents: Arc<Documents<S>>,
        listener: TcpListener,
        caps: ListenerCaps,
        device: DeviceId,
        devices: &[String],
    ) -> Result<Self, Error>
    where
        S: Store + Send + Sync + 'static,
        S::Error: Send + Sync + 'static,
    {
        let address = listener.local_addr().map_err(Error::Serve)?;
        let kept = KeptConnections::new();
        let mut tasks = JoinSet::new();
        let opened = documents.opened();
        tasks.spawn(dial_each_opened(
            Arc::clone(&documents),
            Arc::clone(&kept),
            opened,
            device,
            devices.to_vec(),
        ));
        tasks.spawn(listen(documents, Arc::clone(&kept), listener, caps, device));
        Ok(Self {
            address,
            kept,
            _tasks: tasks,
        })
    }

    /// The address other devices dial.
    #[must_use]
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// How many connections met and are kept, from now on (D3161).
    #[must_use]
    pub fn counts(&self) -> watch::Receiver<KeptCounts> {
        self.kept.counts()
    }
}

/// Takes every connection that comes on `listener`, each in a task of its own, until it is dropped; refuses one over
/// `caps` (D3186).
async fn listen<S>(
    documents: Arc<Documents<S>>,
    kept: Arc<KeptConnections>,
    listener: TcpListener,
    caps: ListenerCaps,
    device: DeviceId,
) where
    S: Store + Send + Sync + 'static,
    S::Error: Send + Sync + 'static,
{
    // Dropped with the listener's task, which closes every connection it took.
    let mut connections = JoinSet::new();
    let admissions = Admissions::new(caps);
    let refusing = Arc::new(Semaphore::new(REFUSING_AT_ONCE));
    loop {
        while connections.try_join_next().is_some() {}
        let stream = match listener.accept().await {
            Ok((stream, _)) => stream,
            Err(error) => {
                // As when the program has no file handle left: said, and tried again after a while.
                tracing::warn!(%error, "a connection from another device could not be taken");
                sleep(DIAL_AGAIN_AFTER).await;
                continue;
            }
        };
        let admitted = match admissions.admit() {
            Ok(admitted) => admitted,
            Err(cap) => {
                log_refusal(&stream, cap, caps);
                // Over this many at once, a connection is dropped without the closing.
                if let Ok(room) = Arc::clone(&refusing).try_acquire_owned() {
                    connections.spawn(async move {
                        refuse(stream).await;
                        drop(room);
                    });
                }
                continue;
            }
        };
        let documents = Arc::clone(&documents);
        let kept = Arc::clone(&kept);
        connections.spawn(async move {
            let side = Side::Listener {
                in_hello: admitted.in_hello,
            };
            let ended = connect(stream, &documents, side, device, &kept).await;
            tracing::info!(?ended, "a connection another device opened has ended");
            // Open until here.
            drop(admitted.open);
        });
    }
}

/// Says in the log that the connection on `stream` was refused, over `cap` of `caps` (D3186).
fn log_refusal(stream: &TcpStream, cap: CapReached, caps: ListenerCaps) {
    let address = stream
        .peer_addr()
        .map_or_else(|_| String::new(), |address| address.to_string());
    match cap {
        CapReached::Open => {
            tracing::warn!(%address, cap = caps.open(), "a connection from another device was refused: as many as the cap are open");
        }
        CapReached::InHello => {
            tracing::warn!(%address, cap = caps.in_hello(), "a connection from another device was refused: as many as the cap are in their hello");
        }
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

/// Starts a dialler to each of `devices` for every document `opened` tells, until it is dropped, which drops them too.
/// A dialler that ended, as one that reached itself, stays in the set until then: one per document and address.
async fn dial_each_opened<S>(
    documents: Arc<Documents<S>>,
    kept: Arc<KeptConnections>,
    mut opened: mpsc::UnboundedReceiver<DocumentId>,
    own: DeviceId,
    devices: Vec<String>,
) where
    S: Store + Send + Sync + 'static,
    S::Error: Send + Sync + 'static,
{
    let mut diallers = JoinSet::new();
    // Ends only when it is dropped: `documents`, held here, keeps `opened` open.
    while let Some(id) = opened.recv().await {
        // Its creating step's dot is what a hello names (D3161).
        let document = id.creating_step();
        for device in &devices {
            diallers.spawn(dial(
                Arc::clone(&documents),
                Arc::clone(&kept),
                document,
                own,
                device.clone(),
            ));
        }
    }
}

/// Keeps a connection for `document` to `address` open, dialling again as D3164 says, until it reaches itself or is
/// dropped. `device` is this device's id.
async fn dial<S>(
    documents: Arc<Documents<S>>,
    kept: Arc<KeptConnections>,
    document: Dot,
    device: DeviceId,
    address: String,
) where
    S: Store + Send + Sync + 'static,
    S::Error: Send + Sync + 'static,
{
    let mut wait = at_once(draw());
    loop {
        tokio::select! {
            () = sleep(wait) => {}
            // Its file was put back into the working folder (D3225).
            () = documents.opened_again(DocumentId::of_creating_step(document)) => {}
        }
        let attempt = timeout(ATTEMPT_WITHIN, TcpStream::connect(address.as_str())).await;
        let Ok(Ok(stream)) = attempt else {
            wait = again(draw());
            continue;
        };
        let ended = connect(stream, &documents, Side::Dialler { document }, device, &kept).await;
        tracing::info!(?ended, "a connection to another device has ended");
        if let Ended::Closed(ClosingReason::Twice) | Ended::ClosedByOther(ClosingReason::Twice) = ended {
            // Not while the other connection lives (D3164): once a kept one ended, at once.
            kept.one_ended().await;
            wait = Duration::ZERO;
            continue;
        }
        match wait_after(ended, draw()) {
            Some(next) => wait = next,
            None => return,
        }
    }
}

/// Runs the connection on `stream` until it ends.
async fn connect<S>(
    stream: TcpStream,
    documents: &Documents<S>,
    side: Side,
    device: DeviceId,
    kept: &Arc<KeptConnections>,
) -> Ended
where
    S: Store + Send + 'static,
    S::Error: Send + Sync + 'static,
{
    // So that a small frame, as a ping, is not held back to go with others (D3160).
    let _ = stream.set_nodelay(true);
    // What the connection logs names the other end's address.
    let address = stream
        .peer_addr()
        .map_or_else(|_| String::new(), |address| address.to_string());
    let span = tracing::info_span!("device", %address);
    let (reader, writer) = stream.into_split();
    run(reader, writer, documents, side, device, kept)
        .instrument(span)
        .await
}

/// 64 random bits for a wait; none when the system gives none, which only makes the waits the same every time.
fn draw() -> u64 {
    random::draw().unwrap_or_default()
}

/// How long a dialler waits before it dials again after a connection `ended`, `random` making the wait random;
/// `None` when it dials that address no more in this run, as it reached itself (D3161, D3164).
fn wait_after(ended: Ended, random: u64) -> Option<Duration> {
    let reason = match ended {
        Ended::Closed(reason) | Ended::ClosedByOther(reason) => Some(reason),
        Ended::Broken | Ended::Dropped => None,
    };
    match reason {
        Some(ClosingReason::ReachedItself) => None,
        Some(
            ClosingReason::Limit
            | ClosingReason::Malformed
            | ClosingReason::NotHere
            | ClosingReason::StepFormat
            | ClosingReason::Version,
        ) => Some(WAIT_AFTER_REFUSAL),
        _ => Some(at_once(random)),
    }
}

/// A wait of up to [`DIAL_AT_ONCE_WITHIN`], made by `random`.
fn at_once(random: u64) -> Duration {
    DIAL_AT_ONCE_WITHIN.mul_f64(fraction(random))
}

/// [`DIAL_AGAIN_AFTER`], a quarter shorter or longer as `random` makes it.
fn again(random: u64) -> Duration {
    DIAL_AGAIN_AFTER.mul_f64(0.75 + fraction(random) / 2.0)
}

/// `random` as a number from 0 to 1.
fn fraction(random: u64) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a random fraction for a wait: what the last bits lose does not matter"
    )]
    let fraction = random as f64 / u64::MAX as f64;
    fraction
}

#[cfg(test)]
mod tests;

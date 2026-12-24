//! One connection, from its first byte to its end (D3161, D3162): the preamble and the hellos, within
//! [`HELLO_WITHIN`]; then each end's have, the presence and previews known, catch-up in parts, one per have, caught
//! up, and live steps, presence and previews always sent before any step that waits (D3162). It hands the
//! document host the other end's first have (Taiga #1063) and the other's caught up, and decides nothing about being
//! connected. It never unseals (D3160).

use std::sync::Arc;
use std::time::Duration;

use claudia_core::replication::Dot;
use claudia_core::storage::{STEP_FORMAT, SealedStep, Store};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc;
use tokio::time::timeout;

use super::caps::InHello;
use super::kept::{Keeping, KeptConnections};
use super::link::{Ended, Incoming, QUIET_AFTER, write_queued};
use super::wire::{ClosingReason, HELLO_FRAME_LIMIT, Hello, MAJOR, Message, PREAMBLE, Received, encode};
use crate::Error;
use crate::documents::{ConnectionSender, Documents};
use crate::host::{
    BODY_LIMIT, CatchUpPart, ConnectionEvent, ConnectionKey, Have, LockEntries, PART_BYTES, PART_STEPS, PeerPlace,
    PresenceOutbox, StepRefusal,
};
use crate::program::DocumentId;

/// The preamble and the hello must come within this long of the connection opening (D3163).
pub const HELLO_WITHIN: Duration = Duration::from_secs(5);

/// How many items wait to be written before the connection waits to queue more.
const WRITES_WAITING: usize = 16;

/// Which end of the connection this is.
#[derive(Debug)]
pub(super) enum Side {
    /// The end that dialled, for the document it names.
    Dialler {
        /// The document: the dot of its creating step (D3161).
        document: Dot,
    },
    /// The end whose listener the other dialled: the other's hello names the document (D3161).
    Listener {
        /// The connection's room among those in their hello under the listener's cap, given back as the hellos end
        /// (D3186).
        in_hello: InHello,
    },
}

/// Runs the connection whose bytes come from `reader` and go to `writer`, until it ends, and says how. Steps go to
/// and come from the document host `documents` serves. Of two connections to the same program run for one document,
/// `kept` keeps one (D3161).
pub(super) async fn run<R, W, S>(
    reader: R,
    writer: W,
    documents: &Documents<S>,
    side: Side,
    kept: &Arc<KeptConnections>,
) -> Ended
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
    S: Store + Send + 'static,
    S::Error: Send + Sync + 'static,
{
    let (queue, queued) = mpsc::channel(WRITES_WAITING);
    let writing = write_queued(writer, queued);
    tokio::pin!(writing);
    let exchange = exchange(Incoming::new(reader), queue, documents, side, kept);
    let ended = tokio::select! {
        ended = exchange => ended,
        written = &mut writing => return written.err().unwrap_or(Ended::Broken),
    };
    // The queue closed with the exchange: what it holds, the closing included, is written, unless writing stalls.
    let _ = timeout(QUIET_AFTER, writing).await;
    ended
}

/// The hellos, then the exchange of steps; queues the closing when this end closes.
async fn exchange<R, S>(
    mut incoming: Incoming<R>,
    queue: mpsc::Sender<Vec<u8>>,
    documents: &Documents<S>,
    side: Side,
    kept: &Arc<KeptConnections>,
) -> Ended
where
    R: AsyncRead + Unpin,
    S: Store + Send + 'static,
    S::Error: Send + Sync + 'static,
{
    let dialled_here = matches!(side, Side::Dialler { .. });
    let met = match timeout(HELLO_WITHIN, hellos(&mut incoming, &queue, documents, side)).await {
        Ok(met) => met,
        Err(_) => Err(Ended::Closed(ClosingReason::Limit)),
    };
    let ended = match met {
        Ok(met) => match kept.keep(met.document, met.ours, met.theirs, dialled_here) {
            None => Ended::Closed(ClosingReason::Twice),
            Some(keeping) => match Exchange::attach(met.host, incoming, queue.clone()).await {
                Ok(exchange) => {
                    // The connection's span names the other end's address.
                    let document = DocumentId::of_creating_step(met.document);
                    let program_run = format!("{:016x}", u64::from_be_bytes(met.theirs));
                    tracing::info!(%document, %program_run, "connected to another device");
                    exchange.run(keeping).await
                }
                Err(ended) => ended,
            },
        },
        Err(ended) => ended,
    };
    // Not to an end of another major version, which may not read this version's frames (D3160).
    if let Ended::Closed(reason) = ended
        && reason != ClosingReason::Version
    {
        let _ = queue.send(encode(&Message::Closing(reason))).await;
    }
    ended
}

/// Sends this end's preamble and hello and reads the other's (D3160, D3161): the document host of the document the
/// hellos name.
async fn hellos<R, S>(
    incoming: &mut Incoming<R>,
    queue: &mpsc::Sender<Vec<u8>>,
    documents: &Documents<S>,
    side: Side,
) -> Result<Met, Ended>
where
    R: AsyncRead + Unpin,
    S: Store + Send + 'static,
    S::Error: Send + Sync + 'static,
{
    // A listener's room among those in their hello is given back as this returns, however it returns (D3186).
    let (dialled, _in_hello) = match side {
        Side::Dialler { document } => (Some(document), None),
        Side::Listener { in_hello } => (None, Some(in_hello)),
    };
    send(queue, PREAMBLE.to_vec()).await?;
    if let Some(document) = dialled {
        send(queue, encode(&Message::Hello(hello(documents, document)?))).await?;
    }
    if incoming.preamble().await?.major != MAJOR {
        return Err(Ended::Closed(ClosingReason::Version));
    }
    let theirs = loop {
        match incoming.next_within(HELLO_FRAME_LIMIT).await? {
            Received::Message(Message::Hello(hello)) => break hello,
            // The listener's writer pings while it waits for the dialler's hello (D3164, D3165).
            Received::Message(Message::Ping) => {}
            Received::Message(Message::Closing(reason)) => return Err(Ended::ClosedByOther(reason)),
            _ => return Err(Ended::Closed(ClosingReason::Malformed)),
        }
    };
    let document = match dialled {
        Some(document) if theirs.document != document => {
            return Err(Ended::Closed(ClosingReason::Malformed));
        }
        Some(document) => document,
        None => theirs.document,
    };
    let host = documents
        .connect(DocumentId::of_creating_step(document))
        .map_err(|error| {
            Ended::Closed(match error {
                // Dialled again at once, as when the document host ends.
                Error::Stopping | Error::FileChanging => ClosingReason::Stopping,
                _ => ClosingReason::NotHere,
            })
        })?;
    let ours = hello(documents, document)?;
    if dialled.is_none() {
        send(queue, encode(&Message::Hello(ours.clone()))).await?;
    }
    if theirs.program_run == ours.program_run {
        return Err(Ended::Closed(ClosingReason::ReachedItself));
    }
    // Every step here is of the one format this build writes (D3052).
    if !theirs.step_formats.contains(&STEP_FORMAT) {
        return Err(Ended::Closed(ClosingReason::StepFormat));
    }
    Ok(Met {
        host,
        document,
        ours: ours.program_run,
        theirs: theirs.program_run,
    })
}

/// What the hellos settled.
struct Met {
    /// The document host of the document.
    host: ConnectionSender,
    /// The document: its creating step's dot.
    document: Dot,
    /// This end's program run id, as 8 bytes.
    ours: [u8; 8],
    /// The other end's program run id, as 8 bytes.
    theirs: [u8; 8],
}

/// This end's hello for the document whose creating step is `document`.
fn hello<S: Store + Send + 'static>(documents: &Documents<S>, document: Dot) -> Result<Hello, Ended>
where
    S::Error: Send + Sync + 'static,
{
    // Fails only when the system gives no random numbers.
    let program_run = documents
        .program_run_id(DocumentId::of_creating_step(document))
        .map_err(|_| Ended::Closed(ClosingReason::NotHere))?;
    Ok(Hello {
        document,
        program_run: program_run.to_bytes(),
        step_formats: vec![STEP_FORMAT],
    })
}

/// Queues `bytes` to be written.
async fn send(queue: &mpsc::Sender<Vec<u8>>, bytes: Vec<u8>) -> Result<(), Ended> {
    queue.send(bytes).await.map_err(|_| Ended::Broken)
}

/// A connection after the hellos, attached to its document host.
struct Exchange<R> {
    host: ConnectionSender,
    connection: ConnectionKey,
    events: mpsc::Receiver<ConnectionEvent>,
    incoming: Incoming<R>,
    queue: mpsc::Sender<Vec<u8>>,
    /// Whether this end sent caught up: from then on it is subscribed to live steps.
    sent_caught_up: bool,
    /// Whether the other end sent caught up: from then on, this end sends no have after its steps.
    caught_up_received: bool,
    /// The presence and previews that wait to be sent: sent once the other's first have came, and from then on
    /// before any step (D3162).
    outbox: Arc<PresenceOutbox>,
    /// Whether the other's first have came.
    first_have_came: bool,
}

impl<R> Drop for Exchange<R> {
    fn drop(&mut self) {
        self.host.closed_now(self.connection);
    }
}

impl<R: AsyncRead + Unpin> Exchange<R> {
    /// Attaches the connection to `host` and sends this end's first have (D3162).
    async fn attach(
        host: ConnectionSender,
        incoming: Incoming<R>,
        queue: mpsc::Sender<Vec<u8>>,
    ) -> Result<Self, Ended> {
        let Some((connection, have, events)) = host.attach().await else {
            return Err(Ended::Closed(ClosingReason::Stopping));
        };
        let outbox = Arc::new(PresenceOutbox::default());
        let exchange = Self {
            host,
            connection,
            events,
            incoming,
            queue,
            sent_caught_up: false,
            caught_up_received: false,
            outbox: Arc::clone(&outbox),
            first_have_came: false,
        };
        // Presence is served before the connection's requests, so the outbox is filled before the first have is
        // taken in. A document host that ended is noticed at the next request.
        let _ = exchange.host.subscribe_places(connection, outbox).await;
        send(&exchange.queue, encode(&Message::Have(have))).await?;
        Ok(exchange)
    }

    /// Takes in what comes and passes on what the document host sends, until the connection ends, or another
    /// connection to the same program run is kept in its place (D3161).
    async fn run(mut self, mut keeping: Keeping) -> Ended {
        loop {
            let went = tokio::select! {
                biased;
                () = keeping.replaced() => Err(Ended::Closed(ClosingReason::Twice)),
                () = self.outbox.put_in(), if self.first_have_came => self.send_places().await,
                received = self.incoming.next() => match received {
                    Ok(received) => self.take(received).await,
                    Err(ended) => Err(ended),
                },
                event = self.events.recv() => self.pass_on(event).await,
            };
            if let Err(ended) = went {
                return ended;
            }
        }
    }

    /// Takes in what came from the other end.
    async fn take(&mut self, received: Received) -> Result<(), Ended> {
        match received {
            Received::Message(Message::Have(theirs)) => self.catch_up(theirs).await,
            Received::Message(Message::Steps(steps)) => self.take_steps(steps).await,
            Received::Message(Message::Locks(locks)) => self.take_locks(locks).await,
            Received::Message(Message::Acknowledgement(acknowledgement)) => {
                let told = self.host.acknowledgement(self.connection, acknowledgement).await;
                told.ok_or_else(|| self.host_gone())
            }
            Received::Message(Message::CaughtUp) => {
                self.caught_up_received = true;
                let told = self.host.caught_up_received(self.connection).await;
                told.ok_or_else(|| self.host_gone())
            }
            Received::Message(Message::Presence { opening, number, body }) => {
                self.place_came(PeerPlace::Presence { opening, number, body }).await
            }
            Received::Message(Message::Preview { claim, number, body }) => {
                self.place_came(PeerPlace::Preview { claim, number, body }).await
            }
            Received::Message(Message::Ping) => Ok(()),
            Received::Message(Message::Closing(reason)) => Err(Ended::ClosedByOther(reason)),
            Received::Message(Message::Hello(_)) => Err(Ended::Closed(ClosingReason::Malformed)),
            Received::Unknown(kind) => {
                // Not above debug: a peer could fill the log with them.
                tracing::debug!(kind, "a frame of a kind this version does not know was passed over");
                Ok(())
            }
        }
    }

    /// Sends what `theirs` lacks (D3162): before this end said caught up, one part, the next with the other's next
    /// have; after it, when the other asks anew, every part at once, as the other sends no more haves. Every have goes
    /// to the document host as a first have, which keeps only the first (Taiga #1063).
    async fn catch_up(&mut self, theirs: Have) -> Result<(), Ended> {
        let first = self.host.keep_first_have(self.connection, theirs.clone()).await;
        first.ok_or_else(|| self.host_gone())?;
        // On the first have, the presence and previews known go before catch-up (D3162).
        self.first_have_came = true;
        self.send_places().await?;
        let mut sent = 0;
        loop {
            let part = self.host.catch_up(self.connection, theirs.clone(), sent).await;
            match part.ok_or_else(|| self.host_gone())? {
                CatchUpPart::Steps(steps) => {
                    sent += steps.len();
                    self.send_steps(steps).await?;
                    if !self.sent_caught_up {
                        return Ok(());
                    }
                }
                CatchUpPart::LastSteps(steps) => {
                    self.send_steps(steps).await?;
                    self.send_lock_catch_up(theirs).await?;
                    if !self.sent_caught_up {
                        self.sent_caught_up = true;
                        send(&self.queue, encode(&Message::CaughtUp)).await?;
                    }
                    return Ok(());
                }
            }
        }
    }

    /// Sends catch-up's lock entries `theirs` lacks, in parts, and every acknowledgement known, after the last part of
    /// steps and before caught up (D3162, D3167).
    async fn send_lock_catch_up(&mut self, theirs: Have) -> Result<(), Ended> {
        let caught_up = self.host.lock_catch_up(theirs).await;
        let (parts, acknowledgements) = caught_up.ok_or_else(|| self.host_gone())?;
        for locks in parts {
            send(&self.queue, encode(&Message::Locks(locks))).await?;
        }
        for acknowledgement in acknowledgements {
            send(&self.queue, encode(&Message::Acknowledgement(acknowledgement))).await?;
        }
        Ok(())
    }

    /// Hands the document host the lock entries that came; before the other said caught up, sends this end's have
    /// once they are taken in, as for steps (D3162).
    async fn take_locks(&mut self, locks: LockEntries) -> Result<(), Ended> {
        let taken = self.host.take_locks(self.connection, locks).await;
        let have = taken.ok_or_else(|| self.host_gone())?.map_err(|refusal| {
            Ended::Closed(match refusal {
                StepRefusal::Malformed => ClosingReason::Malformed,
                StepRefusal::Limit => ClosingReason::Limit,
            })
        })?;
        if self.caught_up_received {
            return Ok(());
        }
        send(&self.queue, encode(&Message::Have(have))).await
    }

    /// Hands the document host the steps that came; before the other said caught up, sends this end's have once
    /// they are taken in, which asks for the next part (D3162).
    async fn take_steps(&mut self, steps: Vec<SealedStep>) -> Result<(), Ended> {
        let taken = self.host.take_steps(self.connection, steps).await;
        let have = taken.ok_or_else(|| self.host_gone())?.map_err(|refusal| {
            Ended::Closed(match refusal {
                StepRefusal::Malformed => ClosingReason::Malformed,
                StepRefusal::Limit => ClosingReason::Limit,
            })
        })?;
        if self.caught_up_received {
            return Ok(());
        }
        send(&self.queue, encode(&Message::Have(have))).await
    }

    /// Sends the other end what the document host sent.
    async fn pass_on(&mut self, event: Option<ConnectionEvent>) -> Result<(), Ended> {
        match event {
            Some(ConnectionEvent::Steps(steps)) => self.send_steps(steps).await,
            // Sent also before the other said caught up, when a have follows each frame anyway: then the other sends
            // a part more, whose steps are here already or wait again.
            Some(ConnectionEvent::AskAnew(have)) => send(&self.queue, encode(&Message::Have(have))).await,
            Some(ConnectionEvent::Locks(locks)) => send(&self.queue, encode(&Message::Locks(locks))).await,
            Some(ConnectionEvent::Acknowledgement(acknowledgement)) => {
                send(&self.queue, encode(&Message::Acknowledgement(acknowledgement))).await
            }
            // The document host puts places in the outbox, never on the channel; one that came is sent as it is.
            Some(ConnectionEvent::Place(place)) => send(&self.queue, encode(&message_of(place))).await,
            None => Err(self.host_gone()),
        }
    }

    /// Hands the document host a presence or preview that came: one whose body is over [`BODY_LIMIT`] is not kept,
    /// and the connection stays (D3163). A document host that ended is noticed at the next request.
    async fn place_came(&mut self, place: PeerPlace) -> Result<(), Ended> {
        let (PeerPlace::Presence { body, .. } | PeerPlace::Preview { body, .. }) = &place;
        if body.len() > BODY_LIMIT {
            tracing::debug!(bytes = body.len(), "a presence or preview over the limit was not kept");
            return Ok(());
        }
        let _ = self.host.place_came(self.connection, place).await;
        Ok(())
    }

    /// Sends the presence and previews that wait in the outbox, once the other's first have came (D3162).
    async fn send_places(&mut self) -> Result<(), Ended> {
        if !self.first_have_came {
            return Ok(());
        }
        for place in self.outbox.take() {
            send(&self.queue, encode(&message_of(place))).await?;
        }
        Ok(())
    }

    /// Sends `steps` in frames of a catch-up part's size at most, or one larger step alone, each after the presence
    /// and previews that wait (D3162).
    async fn send_steps(&mut self, steps: Vec<SealedStep>) -> Result<(), Ended> {
        for frame in frames_of(steps) {
            self.send_places().await?;
            send(&self.queue, encode(&Message::Steps(frame))).await?;
        }
        Ok(())
    }

    /// How the connection ends when the document host no longer answers it: the program stops, or the document host
    /// dropped it.
    fn host_gone(&self) -> Ended {
        if self.host.is_closed() {
            Ended::Closed(ClosingReason::Stopping)
        } else {
            Ended::Dropped
        }
    }
}

/// `place` as the message it goes in.
fn message_of(place: PeerPlace) -> Message {
    match place {
        PeerPlace::Presence { opening, number, body } => Message::Presence { opening, number, body },
        PeerPlace::Preview { claim, number, body } => Message::Preview { claim, number, body },
    }
}

/// `steps` in groups of at most [`PART_BYTES`] or [`PART_STEPS`], or one larger step alone, in their order.
fn frames_of(steps: Vec<SealedStep>) -> Vec<Vec<SealedStep>> {
    let mut frames: Vec<Vec<SealedStep>> = Vec::new();
    let mut bytes = 0;
    for step in steps {
        let size = step.bytes.len();
        match frames.last_mut() {
            Some(frame) if frame.len() < PART_STEPS && bytes + size <= PART_BYTES => {
                bytes += size;
                frame.push(step);
            }
            _ => {
                bytes = size;
                frames.push(vec![step]);
            }
        }
    }
    frames
}

#[cfg(test)]
mod tests;

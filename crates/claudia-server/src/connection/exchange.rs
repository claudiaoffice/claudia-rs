//! One connection, from its first byte to its end (D3161, D3162): TLS, the preamble and the hellos, within
//! [`HELLO_WITHIN`]; then each end's have, the presence and previews known, catch-up in parts, one per have, caught
//! up, and live steps, presence and previews always sent before any step that waits (D3162). It hands the
//! document host the other end's first have (Taiga #1063) and the other's caught up, and decides nothing about being
//! connected. It never unseals (D3160).

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use claudia_core::replication::{Dot, OpeningId};
use claudia_core::storage::{SealedStep, Store};
use tokio::io::{AsyncRead, AsyncWrite, split};
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout, timeout_at};

use super::caps::InHello;
use super::kept::Keeping;
use super::link::{Ended, Incoming, QUIET_AFTER, quiet, write_queued};
use super::network_bytes::NetworkBytes;
use super::place_connection;
use super::this_end::ThisEnd;
use super::wire::{ClosingReason, DeviceId, Message, OPENINGS_LIMIT, Received, encode};
use crate::documents::ConnectionSender;
use crate::host::{
    BODY_LIMIT, CatchUpPart, ConnectionEvent, ConnectionKey, Have, LockEntries, PART_BYTES, PART_STEPS, PeerPlace,
    PeopleBytes, PeopleHave, PresenceOutbox, StepRefusal, ToPeer,
};
use crate::places::Reached;
use crate::program::DocumentId;

mod hellos;

use hellos::{DocumentMet, FirstFrames, OtherEnd, hellos, secured};

/// TLS, the preamble and the hello must come within this long of the connection opening (D3163).
pub const HELLO_WITHIN: Duration = Duration::from_secs(5);

/// How many items wait to be written before the connection waits to queue more.
const WRITES_WAITING: usize = 16;

/// Which end of the connection this is, and what it is for.
#[derive(Debug)]
pub(super) enum Side {
    /// The end that dialled a place, for the document it names.
    Dialler {
        /// The document (D3161).
        document: DocumentId,
        /// The place, which has to be who answers.
        device: DeviceId,
    },
    /// The end that dialled for a place connection (D3202).
    PlaceDialler {
        /// Whom it looks for.
        reached: Reached,
    },
    /// The end whose listener the other dialled: the other's first frame says what the connection is for (D3202).
    Listener {
        /// The connection's room among those in their hello under the listener's cap, given back as the hellos end
        /// (D3186).
        in_hello: InHello,
    },
}

/// Runs the connection on `stream` to the other end at `address` until it ends, and says how.
pub(super) async fn run<C, S>(stream: C, address: SocketAddr, this: &ThisEnd<S>, mut side: Side) -> Ended
where
    C: AsyncRead + AsyncWrite + Unpin,
    S: Store + Send + 'static,
    S::Error: Send + Sync + 'static,
{
    let hello_until = Instant::now() + HELLO_WITHIN;
    let bytes = NetworkBytes::new(stream);
    let seen = bytes.seen();
    let secured = tokio::select! {
        biased;
        secured = timeout_at(hello_until, secured(bytes, address, this, &mut side)) => secured,
        () = quiet(&seen) => return Ended::Closed(ClosingReason::Quiet),
    };
    let secured = match secured {
        Ok(Ok(secured)) => secured,
        Ok(Err(ended)) => return ended,
        Err(_) => return Ended::Closed(ClosingReason::Limit),
    };
    let other = OtherEnd {
        device: secured.device,
        address,
        secret: secured.secret,
        hello_until,
    };
    let (reader, writer) = split(secured.stream);
    let (queue, queued) = mpsc::channel(WRITES_WAITING);
    let writing = write_queued(writer, Arc::clone(&seen), queued);
    tokio::pin!(writing);
    let exchange = exchange(Incoming::new(reader, seen), queue, other, this, side);
    let ended = tokio::select! {
        ended = exchange => ended,
        written = &mut writing => return written.err().unwrap_or(Ended::Broken),
    };
    // The queue closed with the exchange: what it holds, the closing included, is written, unless writing stalls.
    let _ = timeout(QUIET_AFTER, writing).await;
    ended
}

/// The hellos, then what the connection is for; queues the closing when this end closes.
async fn exchange<R, S>(
    mut incoming: Incoming<R>,
    queue: mpsc::Sender<Vec<u8>>,
    other: OtherEnd,
    this: &ThisEnd<S>,
    side: Side,
) -> Ended
where
    R: AsyncRead + Unpin,
    S: Store + Send + 'static,
    S::Error: Send + Sync + 'static,
{
    let dialled_here = !matches!(side, Side::Listener { .. });
    let opened = timeout_at(other.hello_until, hellos(&mut incoming, &queue, this, &other, side)).await;
    let ended = match opened.unwrap_or(Err(Ended::Closed(ClosingReason::Limit))) {
        Ok(FirstFrames::Document(met)) => carry_document(incoming, &queue, this, met, dialled_here).await,
        Ok(FirstFrames::Place(opened)) => place_connection::run(incoming, &queue, this, opened).await,
        Err(ended) => ended,
    };
    // Not to an end of another version, which may not read this version's frames (D3160).
    if let Ended::Closed(reason) = ended
        && reason != ClosingReason::Version
    {
        let _ = queue.send(encode(&Message::Closing(reason))).await;
    }
    ended
}

/// Carries the document the hellos named, until the connection ends.
async fn carry_document<R, S>(
    incoming: Incoming<R>,
    queue: &mpsc::Sender<Vec<u8>>,
    this: &ThisEnd<S>,
    met: DocumentMet,
    dialled_here: bool,
) -> Ended
where
    R: AsyncRead + Unpin,
    S: Store + Send + 'static,
    S::Error: Send + Sync + 'static,
{
    let document = met.document;
    let kept = this
        .kept
        .keep(document.creating_step(), met.ours, met.theirs, dialled_here);
    let Some(keeping) = kept else {
        return Ended::Closed(ClosingReason::Twice);
    };
    let to = ToPeer {
        device: met.device,
        replaces_one: keeping.replaces_one(),
    };
    let exchange = match Exchange::attach(met.host, to, incoming, queue.clone()).await {
        Ok(exchange) => exchange,
        Err(ended) => return ended,
    };
    // The connection's span names the other end's address.
    let program_run = format!("{:016x}", u64::from_be_bytes(met.theirs));
    tracing::info!(%document, %program_run, "connected to another device");
    let whole = || {
        // Said also by a device that has nothing yet.
        if this.documents.data().has_document(document) {
            this.places.arrived(document, Some(met.device));
        }
    };
    tokio::select! {
        ended = exchange.run(keeping, whole) => ended,
        // Its person removed the place: the other device is told what a stranger is.
        () = this.places.no_place_any_more(met.device) => Ended::Closed(ClosingReason::NotHere),
    }
}

/// Queues `bytes` to be written.
pub(super) async fn send(queue: &mpsc::Sender<Vec<u8>>, bytes: Vec<u8>) -> Result<(), Ended> {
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
    /// How many steps were sent of what the other lacked as it first said what it has.
    sent: usize,
}

impl<R> Drop for Exchange<R> {
    fn drop(&mut self) {
        self.host.closed_now(self.connection);
    }
}

impl<R: AsyncRead + Unpin> Exchange<R> {
    /// Attaches the connection, which leads `to` a device, to `host` and sends which people records and key slots this end has (D3203), then its first
    /// have (D3162).
    async fn attach(
        host: ConnectionSender,
        to: ToPeer,
        incoming: Incoming<R>,
        queue: mpsc::Sender<Vec<u8>>,
    ) -> Result<Self, Ended> {
        let Some((connection, have, events)) = host.attach(to).await else {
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
            sent: 0,
        };
        // Presence is served before the connection's requests, so the outbox is filled before the first have is
        // taken in. A document host that ended is noticed at the next request.
        let _ = exchange.host.subscribe_places(connection, outbox).await;
        // Before the have, which the other end answers with steps: so its people records and key slots come before any
        // step (D3203).
        let people = exchange.host.people_here().await;
        let people = people.ok_or_else(|| exchange.host_gone())?;
        send(&exchange.queue, encode(&Message::PeopleHave(people))).await?;
        send(&exchange.queue, encode(&Message::Have(have))).await?;
        Ok(exchange)
    }

    /// Takes in what comes and passes on what the document host sends, until the connection ends, or another
    /// connection to the same program run is kept in its place (D3161). Calls `whole` once all the other end had is taken in.
    async fn run(mut self, mut keeping: Keeping, whole: impl Fn()) -> Ended {
        let mut told_whole = false;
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
            if self.caught_up_received && !told_whole {
                told_whole = true;
                whole();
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
            Received::Message(Message::PeopleHave(theirs)) => self.send_lacking_people(theirs).await,
            Received::Message(Message::People(people)) => self.take_people(people).await,
            Received::Message(Message::Openings(records)) => {
                let taken = self.host.take_openings(self.connection, records).await;
                taken.ok_or_else(|| self.host_gone())
            }
            // A second hello, or what belongs on a place connection.
            Received::Message(
                Message::Hello(_)
                | Message::DeviceHello(_)
                | Message::Tags(_)
                | Message::Offer(_)
                | Message::OfferAnswer(_)
                | Message::OfferWithdrawn(_)
                | Message::OfferedDocument(_),
            ) => Err(Ended::Closed(ClosingReason::Malformed)),
            Received::Unknown(kind) => {
                // Not above debug: a peer could fill the log with them.
                tracing::debug!(kind, "a frame of a kind this version does not know was passed over");
                Ok(())
            }
        }
    }

    /// Sends the people records and key slots `theirs` lacks (D3203); from then on, the document host passes on each new
    /// one.
    async fn send_lacking_people(&mut self, theirs: PeopleHave) -> Result<(), Ended> {
        let lacking = self.host.lacking_people(self.connection, theirs).await;
        for people in lacking.ok_or_else(|| self.host_gone())? {
            send(&self.queue, encode(&Message::People(people))).await?;
        }
        Ok(())
    }

    /// Hands the document host the people records and key slots that came.
    async fn take_people(&mut self, people: PeopleBytes) -> Result<(), Ended> {
        let taken = self.host.take_people(Some(self.connection), people).await;
        taken.ok_or_else(|| self.host_gone())?.map_err(closed_as)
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
        // Forward only: the other may have passed over all it was sent, and would be sent the same for ever.
        let mut sent = if self.sent_caught_up { 0 } else { self.sent };
        loop {
            let part = self.host.catch_up(self.connection, theirs.clone(), sent).await;
            match part.ok_or_else(|| self.host_gone())? {
                CatchUpPart::Steps(steps) => {
                    sent += steps.len();
                    self.send_steps(steps).await?;
                    if !self.sent_caught_up {
                        self.sent = sent;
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
            self.send_locks(locks).await?;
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
        let have = taken.ok_or_else(|| self.host_gone())?.map_err(closed_as)?;
        if self.caught_up_received {
            return Ok(());
        }
        send(&self.queue, encode(&Message::Have(have))).await
    }

    /// Hands the document host the steps that came; before the other said caught up, sends this end's have once
    /// they are taken in, which asks for the next part (D3162).
    async fn take_steps(&mut self, steps: Vec<SealedStep>) -> Result<(), Ended> {
        let taken = self.host.take_steps(self.connection, steps).await;
        let have = taken.ok_or_else(|| self.host_gone())?.map_err(closed_as)?;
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
            Some(ConnectionEvent::AskPeopleAnew(have)) => send(&self.queue, encode(&Message::PeopleHave(have))).await,
            Some(ConnectionEvent::People(people)) => send(&self.queue, encode(&Message::People(people))).await,
            Some(ConnectionEvent::Locks(locks)) => self.send_locks(locks).await,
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
            self.send_records_before(frame.iter().map(|step| step.id)).await?;
            send(&self.queue, encode(&Message::Steps(frame))).await?;
        }
        Ok(())
    }

    async fn send_locks(&mut self, locks: LockEntries) -> Result<(), Ended> {
        self.send_records_before(locks.entries.iter().map(|entry| entry.id))
            .await?;
        send(&self.queue, encode(&Message::Locks(locks))).await
    }

    /// Sends the records of the openings whose first step, or first lock entry, is among `ids`, which goes next (D3274): whoever has
    /// that has the record, so nothing has to be known of what the other has.
    async fn send_records_before(&mut self, ids: impl Iterator<Item = Dot>) -> Result<(), Ended> {
        let openings: Vec<OpeningId> = ids.filter(|id| id.counter == 1).map(|id| id.opening).collect();
        if openings.is_empty() {
            return Ok(());
        }
        let records = self.host.opening_records(openings).await;
        for records in records.ok_or_else(|| self.host_gone())?.chunks(OPENINGS_LIMIT) {
            send(&self.queue, encode(&Message::Openings(records.to_vec()))).await?;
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

/// How the connection ends when the document host refused what came for `refusal`.
fn closed_as(refusal: StepRefusal) -> Ended {
    Ended::Closed(match refusal {
        StepRefusal::Malformed => ClosingReason::Malformed,
        StepRefusal::Limit => ClosingReason::Limit,
    })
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

//! What connections to other devices ask of a document host, and what it sends them (Taiga #1059, D3162): the shapes
//! of the design skeleton's §3.4, and the thin task's side of them, which keeps each connection's channel of events
//! and takes the steps of a frame in one by one, so that windows are served between them (D3162).

use std::collections::{BTreeMap, VecDeque};

use claudia_core::replication::{Dot, OpeningId, VersionVector};
use claudia_core::storage::{SealedLock, SealedOpening, SealedStep, Store};
use claudia_encrypt::DeviceId;
use tokio::sync::{mpsc, oneshot};

use super::{DocumentHost, HostOutput, PeerPlace, PeopleBytes, PeopleHave, PresenceOutbox, WallClock};

/// How many events a connection's channel holds. A connection that lets more wait has fallen behind: it is dropped,
/// and its dialler connects again and catches up (D3081).
pub const CONNECTION_EVENTS: usize = 64;

/// A connection's key in its document host, given when it attaches and never given twice there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConnectionKey(pub(super) u64);

impl ConnectionKey {
    /// The key `number`, for tests that play a document host.
    #[cfg(test)]
    pub(crate) fn of(number: u64) -> Self {
        Self(number)
    }
}

/// What an end has stored and delivered (D3050, D3162): its step version vector and its lock version vector.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Have {
    /// The steps.
    pub steps: VersionVector,
    /// The lock entries, pruned ones included (D3032).
    pub locks: VersionVector,
}

/// Lock entries for another device (D3162, D3167): live, or in catch-up once no step is lacking, with the floor when
/// the other lacks what it counts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LockEntries {
    /// The entries, sealed as stored, in the order kept.
    pub entries: Vec<SealedLock>,
    /// The sealed floor (D3066): none in the cut, which prunes nothing between devices (Taiga #1060, Q9).
    pub floor: Option<Vec<u8>>,
}

/// What one replica of the document acknowledged (D3032, D3162): how far it has the steps and the lock entries. Kept
/// and passed on as it came, never combined (D3167).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acknowledgement {
    /// The replica: a random number per device and document, kept beside the document's file (D3162).
    pub replica: [u8; 8],
    /// How far it has the steps.
    pub steps: VersionVector,
    /// How far it has the lock entries, pruned ones included.
    pub locks: VersionVector,
}

/// The two first haves of a connection, what each end held when they met: what the meeting decision is taken on
/// (the design skeleton's Q3, Taiga #1063).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstHaves {
    /// This end's, sent when the connection attached.
    pub ours: Have,
    /// The other end's first.
    pub theirs: Have,
}

impl FirstHaves {
    /// Whether the other end had `step` and this one lacked it.
    pub(super) fn brought(&self, step: Dot) -> bool {
        self.theirs.steps.contains(step) && !self.ours.steps.contains(step)
    }
}

/// Whom a connection leads to, as its hello says (D3161). Kept in memory only: neither stored nor logged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToPeer {
    /// The device at the other end.
    pub device: DeviceId,
    /// Whether the connection is kept in place of an earlier one between the same two devices, which closes (D3161).
    pub replaces_one: bool,
}

#[cfg(test)]
impl ToPeer {
    /// Some device, for tests in which it does not matter which.
    pub(crate) const SOME: Self = Self {
        device: DeviceId([1; 32]),
        replaces_one: false,
    };
}

/// A part of catch-up (D3162): at most [`PART_BYTES`] or [`PART_STEPS`], or one larger step alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatchUpPart {
    /// Steps the other lacks, with more after them: the next part is asked for with the other's next have.
    Steps(Vec<SealedStep>),
    /// The last steps the other lacks, maybe none: the connection is subscribed to live steps with them, in the same
    /// request, so that nothing is missed or sent twice; caught up follows.
    LastSteps(Vec<SealedStep>),
}

/// The most bytes of sealed steps in one part of catch-up, unless one step alone is larger (D3162).
pub const PART_BYTES: usize = 64 * 1024;

/// The most steps in one part of catch-up (D3162).
pub const PART_STEPS: usize = 200;

/// Why a document host refuses a step from another device: the connection closes with the reason of the same name
/// (D3163).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepRefusal {
    /// Its bytes are not a step of a format this build reads.
    Malformed,
    /// It has more parents than the limit (D3163).
    Limit,
}

/// What a document host sends a connection, on the connection's bounded channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionEvent {
    /// Steps delivered here, and so stored (D3050), in the order delivered, sealed as stored: made here or received
    /// from any other connection (P2P design, decision 7).
    Steps(Vec<SealedStep>),
    /// Send this have, as steps the connection brought that waited were dropped, or steps it brought again
    /// while another connection's copy waited (D3163): the other end's catch-up offers them again, as only what was
    /// delivered is in the version vectors.
    AskAnew(Have),
    /// Send that this end has these people records, lines with keys and key slots, as a record names a line that isn't here: the other end answers with
    /// all that is lacking.
    AskPeopleAnew(PeopleHave),
    /// Lock entries delivered here, and so stored, in the order delivered, sealed as stored: made here or received
    /// from any other connection (Taiga #1060).
    Locks(LockEntries),
    /// People records and key slots that are new here, made here or received from any other connection (D3203).
    People(PeopleBytes),
    /// An acknowledgement, this device's own or one that came and was news, passed on as it came (D3162).
    Acknowledgement(Acknowledgement),
    /// A presence or preview to send (D3162): it goes to the connection's [`PresenceOutbox`], never its channel, so that
    /// it never waits behind steps nor fills the channel.
    Place(PeerPlace),
}

/// What a connection to another device asks of a document host (Taiga #1059), on the connections' channel.
#[derive(Debug)]
pub(crate) enum ConnectionRequest {
    /// Take in a step that came from no connection, sealed: standing in for the steps windows make, until Taiga
    /// #1044, so that the tests can make steps on a device. It is passed on to every connection subscribed.
    Receive(SealedStep),
    /// Attach a connection: answered with its key and this end's have, its first, and not yet subscribed.
    Attach {
        /// Whom it leads to.
        to: ToPeer,
        /// The connection's channel of events.
        events: mpsc::Sender<ConnectionEvent>,
        /// Where the answer goes.
        answer: oneshot::Sender<(ConnectionKey, Have)>,
    },
    /// The other end's first have, kept for the meeting decision (Taiga #1063).
    FirstHave {
        /// The connection.
        connection: ConnectionKey,
        /// The other's first have.
        theirs: Have,
    },
    /// The next part of catch-up for `theirs`: one pass through what is here, from its start when `sent` is 0. It goes on where it was,
    /// whatever the other kept of what it was sent, as it may pass some over for good.
    CatchUp {
        /// The connection.
        connection: ConnectionKey,
        /// What the other has.
        theirs: Have,
        /// How many steps were sent in this pass.
        sent: usize,
        /// Where the part goes; dropped when the store cannot be read.
        answer: oneshot::Sender<CatchUpPart>,
    },
    /// Take in steps from the other end, one by one, windows served between them; answered with this end's have
    /// once all are taken in, or why one was refused, the rest then passed over.
    Steps {
        /// The connection.
        connection: ConnectionKey,
        /// The steps, sealed as they came.
        steps: Vec<SealedStep>,
        /// Where the answer goes.
        answer: oneshot::Sender<Result<Have, StepRefusal>>,
    },
    /// Take in lock entries from the other end; answered as [`ConnectionRequest::Steps`] is (Taiga #1060).
    Locks {
        /// The connection.
        connection: ConnectionKey,
        /// The entries, sealed as they came, and a floor.
        locks: LockEntries,
        /// Where the answer goes.
        answer: oneshot::Sender<Result<Have, StepRefusal>>,
    },
    /// The records of `openings`, whose first step or first lock entry is about to be sent (D3274).
    OpeningRecords {
        /// The openings.
        openings: Vec<OpeningId>,
        /// Where the records go, none for one without; dropped when the store cannot be read.
        answer: oneshot::Sender<Vec<SealedOpening>>,
    },
    /// Take in records of openings from the other end.
    Openings {
        /// The connection; `None` for one that came from none, as [`ConnectionRequest::Receive`] says.
        connection: Option<ConnectionKey>,
        /// The records, as they came.
        records: Vec<SealedOpening>,
    },
    /// Which people records and key slots are here (D3203).
    PeopleHere {
        /// Where the answer goes; dropped when the store cannot be read.
        answer: oneshot::Sender<PeopleHave>,
    },
    /// The people records and key slots `theirs` lacks. In the same request the connection is subscribed to each new one,
    /// so that none falls between.
    LackingPeople {
        /// The connection.
        connection: ConnectionKey,
        /// What the other has.
        theirs: PeopleHave,
        /// Where they go, in parts; dropped when the store cannot be read.
        answer: oneshot::Sender<Vec<PeopleBytes>>,
    },
    /// Take in people records and key slots; answered once they are stored.
    People {
        /// The connection they came on; `None` when they were made here.
        connection: Option<ConnectionKey>,
        /// What came.
        people: PeopleBytes,
        /// Where the answer goes.
        answer: oneshot::Sender<Result<(), StepRefusal>>,
    },
    /// Catch-up's lock entries and acknowledgements for `theirs`, after the last part of steps (D3162).
    LockCatchUp {
        /// What the other has.
        theirs: Have,
        /// Where they go; dropped when the store cannot be read.
        answer: oneshot::Sender<(Vec<LockEntries>, Vec<Acknowledgement>)>,
    },
    /// An acknowledgement from the other end (D3162).
    Acknowledgement {
        /// The connection.
        connection: ConnectionKey,
        /// The acknowledgement, as it came.
        acknowledgement: Acknowledgement,
    },
    /// The other end said caught up (D3162).
    CaughtUpReceived(ConnectionKey),
    /// The connection closed: it is sent nothing more.
    Closed(ConnectionKey),
}

/// What a connection to another device asks of a document host about presence and previews (D3162), on a channel of
/// their own, which the document host serves after the windows' and before the connections' (Taiga #1061).
#[derive(Debug)]
pub(crate) enum PresenceRequest {
    /// Send the connection, from now on, the presence and previews that are news here, through `outbox`; it is first
    /// given every one known.
    Subscribe {
        /// The connection.
        connection: ConnectionKey,
        /// Where its presence and previews wait to be sent.
        outbox: std::sync::Arc<PresenceOutbox>,
    },
    /// A presence or preview the other end sent.
    Came {
        /// The connection.
        connection: ConnectionKey,
        /// What came.
        place: PeerPlace,
    },
}

/// A frame of steps from a connection that a document host is taking in.
#[derive(Debug)]
struct IncomingSteps {
    connection: ConnectionKey,
    steps: VecDeque<SealedStep>,
    answer: oneshot::Sender<Result<Have, StepRefusal>>,
}

/// The thin task's side of the connections: each one's channel of events, and the frames of steps being taken in.
#[derive(Debug, Default)]
pub(crate) struct ConnectionChannels {
    events: BTreeMap<ConnectionKey, mpsc::Sender<ConnectionEvent>>,
    incoming: VecDeque<IncomingSteps>,
    /// Each subscribed connection's presence and previews that wait to be sent (D3162).
    outboxes: BTreeMap<ConnectionKey, std::sync::Arc<PresenceOutbox>>,
    /// What detaching connections gave the windows, sent with the next output (Taiga #1061): their presence forgotten.
    detached: HostOutput,
    /// The wall clock the core is told the time from.
    clock: WallClock,
}

impl ConnectionChannels {
    /// No connection yet, with the core told the time from `clock`.
    pub(crate) fn reading(clock: WallClock) -> Self {
        Self {
            clock,
            ..Self::default()
        }
    }

    /// Whether a step of a frame waits to be taken in.
    pub(crate) fn has_incoming(&self) -> bool {
        !self.incoming.is_empty()
    }

    /// Takes over `connection`'s channel of events, which a first replica's document host took before the document
    /// came (Taiga #1062); the document host core adopts the connection beside it.
    pub(crate) fn adopt(&mut self, connection: ConnectionKey, events: mpsc::Sender<ConnectionEvent>) {
        self.events.insert(connection, events);
    }

    /// Serves `request`, sends each connection its events, and returns the rest of what the document host gave: the
    /// windows' events (D3094).
    pub(crate) fn serve<S: Store>(&mut self, host: &mut DocumentHost<S>, request: ConnectionRequest) -> HostOutput
    where
        S::Error: Send + Sync + 'static,
    {
        match request {
            ConnectionRequest::Receive(step) => {
                // Refused only with a warning: no connection brought it.
                let output = host.receive(None, &step, self.clock.now()).unwrap_or_default();
                return self.send(host, output);
            }
            ConnectionRequest::Attach { to, events, answer } => {
                self.drop_closed(host);
                let (connection, have, output) = host.attach_connection(to, self.clock.now());
                self.events.insert(connection, events);
                if answer.send((connection, have)).is_err() {
                    self.detach(host, connection);
                }
                return self.send(host, output);
            }
            ConnectionRequest::FirstHave { connection, theirs } => host.keep_first_have(connection, theirs),
            ConnectionRequest::CatchUp {
                connection,
                theirs,
                sent,
                answer,
            } if self.events.contains_key(&connection) => {
                // When the store cannot be read, the answer is dropped, which closes the connection.
                let _ = host.catch_up(connection, &theirs, sent).map(|part| answer.send(part));
            }
            // A frame from a connection detached already, as one dropped for falling behind (D3081), is not taken in:
            // its steps would count for no one. Its answer is dropped, which ends the connection.
            ConnectionRequest::Steps {
                connection,
                steps,
                answer,
            } if self.events.contains_key(&connection) => self.incoming.push_back(IncomingSteps {
                connection,
                steps: steps.into(),
                answer,
            }),
            // Taken in at once: lock entries are small, and a frame of them is one part of catch-up at most.
            ConnectionRequest::Locks {
                connection,
                locks,
                answer,
            } if self.events.contains_key(&connection) => {
                let (answer_with, output) = match host.receive_locks(Some(connection), &locks, self.clock.now()) {
                    Ok(output) => (Ok(host.have()), output),
                    Err(refusal) => (Err(refusal), HostOutput::default()),
                };
                let _ = answer.send(answer_with);
                return self.send(host, output);
            }
            ConnectionRequest::OpeningRecords { openings, answer } => {
                // As above.
                let _ = host.opening_records(&openings).map(|records| answer.send(records));
            }
            ConnectionRequest::Openings { connection, records }
                if connection.is_none_or(|connection| self.events.contains_key(&connection)) =>
            {
                let output = host.take_openings(connection, records, self.clock.now());
                return self.send(host, output);
            }
            // When the store cannot be read, the answer is dropped, which closes the connection.
            ConnectionRequest::PeopleHere { answer } => {
                let _ = host.people_have().map(|here| answer.send(here));
            }
            ConnectionRequest::LackingPeople {
                connection,
                theirs,
                answer,
            } => {
                let _ = host
                    .lacking_people(connection, &theirs)
                    .map(|lacking| answer.send(lacking));
            }
            ConnectionRequest::People {
                connection,
                people,
                answer,
            } => return self.serve_people(host, connection, people, answer),
            // From a connection the document host let go: dropped, which closes it. Its catch-up would begin again for ever.
            ConnectionRequest::Steps { .. }
            | ConnectionRequest::Locks { .. }
            | ConnectionRequest::Openings { .. }
            | ConnectionRequest::CatchUp { .. } => {}
            ConnectionRequest::LockCatchUp { theirs, answer } => {
                // When the store cannot be read, the answer is dropped, which closes the connection.
                let _ = host.lock_catch_up(&theirs).map(|caught_up| answer.send(caught_up));
            }
            ConnectionRequest::Acknowledgement {
                connection,
                acknowledgement,
            } => {
                let events = host.receive_acknowledgement(connection, acknowledgement);
                self.send_to_connections(host, events);
            }
            ConnectionRequest::CaughtUpReceived(connection) => {
                let output = host.caught_up_received(connection, self.clock.now());
                return self.send(host, output);
            }
            ConnectionRequest::Closed(connection) => self.detach(host, connection),
        }
        HostOutput::default()
    }

    /// Takes in the people records `people` that `connection` brought, answers it, and returns the rest of what the document host gave.
    fn serve_people<S: Store>(
        &mut self,
        host: &mut DocumentHost<S>,
        connection: Option<ConnectionKey>,
        people: PeopleBytes,
        answer: oneshot::Sender<Result<(), StepRefusal>>,
    ) -> HostOutput
    where
        S::Error: Send + Sync + 'static,
    {
        let (answer_with, output) = match host.take_people(connection, people, self.clock.now()) {
            Ok(output) => (Ok(()), output),
            Err(refusal) => (Err(refusal), HostOutput::default()),
        };
        // When the store failed, the answer is dropped: nobody is told that what was not stored was. A connection
        // that stopped waiting has closed: its `Closed` follows.
        if !host.store_failed() {
            let _ = answer.send(answer_with);
        }
        self.send(host, output)
    }

    /// Serves `request`, about presence and previews, and returns what the document host gave, to send (D3094).
    pub(crate) fn serve_presence<S: Store>(
        &mut self,
        host: &mut DocumentHost<S>,
        request: PresenceRequest,
    ) -> HostOutput
    where
        S::Error: Send + Sync + 'static,
    {
        match request {
            // A connection detached already, as one dropped for falling behind, is not subscribed.
            PresenceRequest::Subscribe { connection, outbox } if self.events.contains_key(&connection) => {
                for place in host.subscribe_places(connection, self.clock.now()) {
                    outbox.put(place);
                }
                self.outboxes.insert(connection, outbox);
                HostOutput::default()
            }
            PresenceRequest::Came { connection, place } if self.events.contains_key(&connection) => {
                host.peer_place(connection, &place, self.clock.now())
            }
            PresenceRequest::Subscribe { .. } | PresenceRequest::Came { .. } => HostOutput::default(),
        }
    }

    /// Takes in the next step of the first frame waiting, sends each connection its events, and returns the rest of
    /// what the document host gave (D3094); answers the frame once it is all taken in, or once a step of it is refused.
    pub(crate) fn take_one_step<S: Store>(&mut self, host: &mut DocumentHost<S>) -> HostOutput
    where
        S::Error: Send + Sync + 'static,
    {
        // Called only while a frame waits (`has_incoming`): nothing is taken in otherwise.
        self.take_a_step_of_the_first_frame(host).unwrap_or_default()
    }

    fn take_a_step_of_the_first_frame<S: Store>(&mut self, host: &mut DocumentHost<S>) -> Option<HostOutput>
    where
        S::Error: Send + Sync + 'static,
    {
        let frame = self.incoming.front_mut()?;
        let connection = frame.connection;
        let taken = frame
            .steps
            .pop_front()
            .map(|step| host.receive(Some(connection), &step, self.clock.now()));
        let refused = matches!(taken, Some(Err(_)));
        if (refused || frame.steps.is_empty())
            && let Some(frame) = self.incoming.pop_front()
        {
            let answer = match taken {
                Some(Err(refusal)) => Err(refusal),
                _ => Ok(host.have()),
            };
            // A connection that stopped waiting has closed: it sends `Closed`.
            let _ = frame.answer.send(answer);
        }
        Some(match taken {
            Some(Ok(output)) => self.send(host, output),
            _ => HostOutput::default(),
        })
    }

    /// Sends each connection its events of `output` (see [`ConnectionChannels::send_to_connections`]), and returns the
    /// rest, for the windows.
    pub(crate) fn send<S: Store>(&mut self, host: &mut DocumentHost<S>, mut output: HostOutput) -> HostOutput
    where
        S::Error: Send + Sync + 'static,
    {
        let connections = std::mem::take(&mut output.connections);
        self.send_to_connections(host, connections);
        // What detaching connections gave goes after what the command gave; detaching one may detach another.
        loop {
            let detached = std::mem::take(&mut self.detached);
            if detached == HostOutput::default() {
                break;
            }
            output.windows.extend(detached.windows);
            output.made.extend(detached.made);
            self.send_to_connections(host, detached.connections);
        }
        output
    }

    /// Sends each connection its events without waiting: a connection whose channel is full has fallen behind, and
    /// one whose channel is closed is gone; either is dropped (D3081).
    fn send_to_connections<S: Store>(
        &mut self,
        host: &mut DocumentHost<S>,
        events: Vec<(ConnectionKey, ConnectionEvent)>,
    ) where
        S::Error: Send + Sync + 'static,
    {
        for (connection, event) in events {
            if let ConnectionEvent::Place(place) = event {
                // A connection not subscribed yet is given every place known when it subscribes.
                if let Some(outbox) = self.outboxes.get(&connection) {
                    outbox.put(place);
                }
                continue;
            }
            let sent = self
                .events
                .get(&connection)
                .is_some_and(|channel| channel.try_send(event).is_ok());
            if !sent {
                self.detach(host, connection);
            }
        }
    }

    /// Sends each connection its last events, what closing the document host made, without waiting: one that fell
    /// behind or is gone misses them, and catches them up when it next connects.
    pub(crate) fn send_last(&self, events: Vec<(ConnectionKey, ConnectionEvent)>) {
        for (connection, event) in events {
            if let ConnectionEvent::Place(place) = event {
                if let Some(outbox) = self.outboxes.get(&connection) {
                    outbox.put(place);
                }
            } else if let Some(channel) = self.events.get(&connection) {
                let _ = channel.try_send(event);
            }
        }
    }

    /// Forgets every connection whose channel of events is closed: one that ended without its `Closed` reaching the
    /// document host, as when the connections' channel was full. Done as each connection attaches, so that entries of
    /// connections not subscribed, which no step is sent to, cannot pile up.
    fn drop_closed<S: Store>(&mut self, host: &mut DocumentHost<S>)
    where
        S::Error: Send + Sync + 'static,
    {
        let closed: Vec<ConnectionKey> = self
            .events
            .iter()
            .filter(|(_, channel)| channel.is_closed())
            .map(|(&connection, _)| connection)
            .collect();
        for connection in closed {
            self.detach(host, connection);
        }
    }

    /// Drops `connection`'s channel, which closes it, and its frames not taken in yet, so that no step counts for it
    /// any more, and forgets it in the document host. The connections asked anew for steps it brought are sent their
    /// have without waiting; one whose channel is full has fallen behind and is dropped too (D3081).
    fn detach<S: Store>(&mut self, host: &mut DocumentHost<S>, connection: ConnectionKey)
    where
        S::Error: Send + Sync + 'static,
    {
        self.events.remove(&connection);
        self.incoming.retain(|frame| frame.connection != connection);
        self.outboxes.remove(&connection);
        let forgotten = host.forget_places_of(connection, self.clock.now());
        self.detached.windows.extend(forgotten.windows);
        self.detached.connections.extend(forgotten.connections);
        self.detached.made.extend(forgotten.made);
        let detached = host.detach_connection(connection);
        self.detached.windows.extend(detached.windows);
        for (other, event) in detached.connections {
            let sent = self
                .events
                .get(&other)
                .is_some_and(|channel| channel.try_send(event).is_ok());
            if !sent {
                self.detach(host, other);
            }
        }
    }
}

#[cfg(test)]
mod tests;

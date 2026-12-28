//! The document host's core, for connections to other devices (Taiga #1059, D3162): attaching one, catch-up in parts
//! from the store, taking in steps it unseals (D3160), and passing on what was delivered, and so stored (D3050), to
//! every other connection subscribed (P2P design, decision 7). What "connected" or "apart" means is not decided here
//! (Taiga #1063): the core keeps each connection's two first haves and whether the other said caught up.

use std::collections::BTreeMap;

use claudia_core::replication::{Dot, ReceiveError, VersionVector};
use claudia_core::storage::{OverLimit, SealedLock, SealedStep, Store};

#[cfg(doc)]
use super::buffer_shares::ASK_ANEW_AFTER;
use super::buffer_shares::Waiting;
use super::who_writes::Counts;
use super::{DocumentHost, HostNow, HostOutput, MadeHere, ShownTextChange};
use crate::host::connections::{
    CatchUpPart, ConnectionEvent, ConnectionKey, FirstHaves, Have, LockEntries, PART_BYTES, PART_STEPS, StepRefusal,
};

/// The connections attached to a document host, and those a first replica's document host attached before its
/// document came, which the document host takes over as they stand (Taiga #1062, D3191).
#[derive(Debug, Default)]
pub struct AttachedConnections {
    /// The key the next connection attached gets: keys are never given twice in one document host, nor before it in
    /// the first replica's that handed it its connections.
    next: u64,
    attached: BTreeMap<ConnectionKey, Attached>,
    /// Those that attached before the document had met another device.
    in_first_meeting: BTreeMap<ConnectionKey, BeforeMeeting>,
    /// The lock entries that were here as the first connection attached, also once it is gone; `None` before.
    locks_before_any: Option<VersionVector>,
}

impl AttachedConnections {
    /// Attaches a connection, not yet subscribed, to which this end's first have is `ours`: its key.
    pub(crate) fn attach(&mut self, ours: Have) -> ConnectionKey {
        let key = ConnectionKey(self.next);
        self.next += 1;
        self.locks_before_any.get_or_insert_with(|| ours.locks.clone());
        let attached = Attached {
            ours,
            theirs: None,
            subscribed: false,
            subscribed_to_people: false,
            caught_up_received: false,
        };
        self.attached.insert(key, attached);
        key
    }

    /// Keeps that `connection` attached before the document had met another device, which stood as `before` says.
    fn count_to_first_meeting(&mut self, connection: ConnectionKey, before: BeforeMeeting) {
        self.in_first_meeting.insert(connection, before);
    }

    /// What was here, and there, as the document first met who had `step`, which was not here (D3226): the first haves of the
    /// connection that was the first of those whose other end had it, and how the document stood. `None` for a step of no first
    /// meeting.
    pub(super) fn as_first_met(&self, step: Dot) -> Option<(FirstHaves, BeforeMeeting)> {
        self.in_first_meeting
            .iter()
            .filter_map(|(connection, &before)| Some((self.attached.get(connection)?.first_haves()?, before)))
            .find(|(first, _)| first.brought(step))
    }

    /// Whether the lock entry `entry` was here before any connection attached, so that none brought it, nor one that is gone.
    pub(super) fn was_here_before_any(&self, entry: Dot) -> bool {
        self.locks_before_any
            .as_ref()
            .is_some_and(|before| before.contains(entry))
    }

    /// Whether `connection` is attached.
    pub(crate) fn has(&self, connection: ConnectionKey) -> bool {
        self.attached.contains_key(&connection)
    }

    /// Keeps `theirs` as the other end's first have of `connection`; a later one is passed over.
    pub(crate) fn keep_first_have(&mut self, connection: ConnectionKey, theirs: Have) {
        if let Some(attached) = self.attached.get_mut(&connection) {
            attached.theirs.get_or_insert(theirs);
        }
    }

    /// Subscribes `connection` to every step delivered, as with the last part of catch-up.
    pub(crate) fn subscribe(&mut self, connection: ConnectionKey) {
        if let Some(attached) = self.attached.get_mut(&connection) {
            attached.subscribed = true;
        }
    }

    /// Subscribes `connection` to every people record and key slot that is new here.
    pub(crate) fn subscribe_to_people(&mut self, connection: ConnectionKey) {
        if let Some(attached) = self.attached.get_mut(&connection) {
            attached.subscribed_to_people = true;
        }
    }

    /// The connections subscribed to people records and key slots, in the order they attached.
    pub(super) fn subscribed_to_people(&self) -> impl Iterator<Item = ConnectionKey> + '_ {
        let subscribed = self
            .attached
            .iter()
            .filter(|(_, attached)| attached.subscribed_to_people);
        subscribed.map(|(&key, _)| key)
    }

    /// Keeps that the other end of `connection` said caught up.
    pub(crate) fn caught_up_received(&mut self, connection: ConnectionKey) {
        if let Some(attached) = self.attached.get_mut(&connection) {
            attached.caught_up_received = true;
        }
    }

    /// The connections whose other end said caught up.
    pub(super) fn caught_up(&self) -> impl Iterator<Item = ConnectionKey> + '_ {
        let caught_up = self.attached.iter().filter(|(_, attached)| attached.caught_up_received);
        caught_up.map(|(&key, _)| key)
    }

    /// The connections whose other end said caught up, which are kept as not caught up from now on.
    fn take_caught_up(&mut self) -> Vec<ConnectionKey> {
        self.attached
            .iter_mut()
            .filter_map(|(&key, attached)| std::mem::take(&mut attached.caught_up_received).then_some(key))
            .collect()
    }

    /// Whether any is attached.
    pub(super) fn any(&self) -> bool {
        !self.attached.is_empty()
    }

    /// Whether any attached before the document had met another device, and is attached still.
    pub(super) fn any_in_first_meeting(&self) -> bool {
        !self.in_first_meeting.is_empty()
    }

    /// Forgets `connection`; one not attached is passed over.
    pub(crate) fn detach(&mut self, connection: ConnectionKey) {
        self.attached.remove(&connection);
        self.in_first_meeting.remove(&connection);
    }
}

/// What a document host keeps of one connection.
#[derive(Debug)]
struct Attached {
    /// This end's first have, told when it attached.
    ours: Have,
    /// The other end's first have, once it came.
    theirs: Option<Have>,
    /// Whether it is sent every step delivered: from the last part of catch-up on.
    subscribed: bool,
    /// Whether it is sent every people record and key slot that is new here: once it was sent those the other end lacked
    /// (D3203).
    subscribed_to_people: bool,
    /// Whether the other end said caught up.
    caught_up_received: bool,
}

/// How a document that met no other device yet stood as a connection attached.
#[derive(Debug, Clone, Copy)]
pub(super) struct BeforeMeeting {
    /// Whether the last place that has the document had been removed (D3218).
    pub(super) alone: bool,
    /// Whether, then, a crash had left typing unfinished that the first have says nothing of, as nobody was signed in.
    pub(super) typed_unseen: bool,
}

impl Attached {
    /// The two first haves, once the other's came.
    fn first_haves(&self) -> Option<FirstHaves> {
        Some(FirstHaves {
            ours: self.ours.clone(),
            theirs: self.theirs.clone()?,
        })
    }
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// What this end has stored and delivered (D3050): its steps, and its lock entries, pruned ones included.
    #[must_use]
    pub fn have(&self) -> Have {
        Have {
            steps: self.replica.history().version_vector().clone(),
            locks: self.replica.acknowledged().locks,
        }
    }

    /// The connections subscribed, in the order they attached.
    pub(super) fn subscribed(&self) -> impl Iterator<Item = ConnectionKey> + '_ {
        self.connections
            .attached
            .iter()
            .filter(|(_, attached)| attached.subscribed)
            .map(|(&key, _)| key)
    }

    /// Attaches a connection at `now`, not yet subscribed: its key, this end's first have, and what attaching gave.
    /// Before a meeting that is to be decided, the live session ends first, so that the first have holds every word written
    /// until then (Taiga #1063).
    pub fn attach_connection(&mut self, now: HostNow) -> (ConnectionKey, Have, HostOutput) {
        let output = self.end_live_before_meeting(now);
        let have = self.have();
        let connection = self.connections.attach(have.clone());
        if !self.met.has_met {
            let alone = self.is_alone();
            let typed_unseen = alone && self.user().is_none() && self.folder.has_unfinished_typing();
            let before = BeforeMeeting { alone, typed_unseen };
            self.connections.count_to_first_meeting(connection, before);
        }
        (connection, have, output)
    }

    /// Takes over `connections`, which a first replica's document host attached before its document came (Taiga
    /// #1062, D3191), each under its key and as it stands, its first have the empty one, which this replica, opened
    /// empty, has too. Called before any connection attaches here. Returns the connections whose other end said caught
    /// up before: they are taken over as not caught up, and the caller tells [`DocumentHost::caught_up_received`] of
    /// each, so that this device acknowledges and counts the document met, as for a caught up that comes later.
    pub fn take_over_connections(&mut self, mut connections: AttachedConnections) -> Vec<ConnectionKey> {
        let caught_up = connections.take_caught_up();
        self.connections = connections;
        caught_up
    }

    /// Keeps `theirs` as the other end's first have of `connection`; a later one is passed over.
    pub fn keep_first_have(&mut self, connection: ConnectionKey, theirs: Have) {
        self.connections.keep_first_have(connection, theirs);
    }

    /// The two first haves of `connection`, once the other's came (Taiga #1063).
    #[must_use]
    pub fn first_haves(&self, connection: ConnectionKey) -> Option<FirstHaves> {
        self.connections.attached.get(&connection)?.first_haves()
    }

    /// Keeps that the other end of `connection` said caught up, at `now`: its catch-up is taken in, so this device's
    /// acknowledgement goes to every connection subscribed (D3162). The device is connected (D3164), the document has
    /// met another device, and the first connection to catch up after the device was apart decides on its first haves
    /// (Taiga #1063).
    pub fn caught_up_received(&mut self, connection: ConnectionKey, now: HostNow) -> HostOutput {
        let was_connected = self.connected();
        if !self.connections.has(connection) {
            return HostOutput::default();
        }
        self.connections.caught_up_received(connection);
        let mut output = HostOutput {
            connections: self.send_own_acknowledgement(now),
            ..HostOutput::default()
        };
        let met = self.met(connection, was_connected, now);
        output.windows.extend(met.windows);
        output.connections.extend(met.connections);
        output.made.extend(met.made);
        self.finish(output, now, ShownTextChange::Any { cause: None })
    }

    /// Whether one of the document's connections is caught up: the device is connected (D3164).
    #[must_use]
    pub fn connected(&self) -> bool {
        self.connections
            .attached
            .values()
            .any(|attached| attached.caught_up_received)
    }

    /// Whether `connection` is attached.
    pub(super) fn is_attached(&self, connection: ConnectionKey) -> bool {
        self.connections.has(connection)
    }

    /// Whether the other end of `connection` said caught up.
    #[must_use]
    pub fn has_caught_up_received(&self, connection: ConnectionKey) -> bool {
        self.connections
            .attached
            .get(&connection)
            .is_some_and(|attached| attached.caught_up_received)
    }

    /// How many steps wait in the causal buffer.
    #[cfg(test)]
    pub(crate) fn waiting_steps(&self) -> usize {
        self.replica.history().buffered()
    }

    /// How many connections are attached.
    #[cfg(test)]
    pub(crate) fn attached_connections(&self) -> usize {
        self.connections.attached.len()
    }

    /// Detaches `connection`: it is sent nothing more, and the steps and lock entries it brought that still wait are
    /// dropped (D3163). Returns what goes to the other connections: a have to send, for those that brought one of
    /// the steps dropped again; and, when it was the last connection caught up, `connected` for each window, not
    /// connected (D3164). One not attached is passed over.
    pub fn detach_connection(&mut self, connection: ConnectionKey) -> HostOutput {
        let was_connected = self.connected();
        self.connections.detach(connection);
        let mut output = HostOutput {
            connections: self.drop_buffer_share(connection),
            ..HostOutput::default()
        };
        if was_connected && !self.connected() {
            self.tell_connected(&mut output);
        }
        output
    }

    /// Drops the steps and lock entries `connection` brought that wait, and says which connections are asked anew for
    /// them: those attached that brought one again.
    fn drop_buffer_share(&mut self, connection: ConnectionKey) -> Vec<(ConnectionKey, ConnectionEvent)> {
        let taken = self.buffer_shares.take(connection);
        if taken.steps.is_empty() && taken.locks.is_empty() {
            return Vec::new();
        }
        self.replica.drop_waiting(&taken.steps);
        self.replica.drop_waiting_locks(&taken.locks);
        self.ask_anew(taken.ask_anew)
    }

    /// A have for each connection whose steps or lock entries have waited [`ASK_ANEW_AFTER`] by `now`, or as long again
    /// since it was asked, and for each that brought one of them again: a step lost on a connection that stays up is
    /// sent again so (D3162, Taiga #1201). Only to those whose other end said caught up: before, a have follows each
    /// frame of catch-up anyway, and one more would start a second round of parts.
    pub(super) fn ask_anew_for_waiting(&mut self, now: HostNow) -> Vec<(ConnectionKey, ConnectionEvent)> {
        let due = self.buffer_shares.ask_anew_due(now.wall_seconds);
        let caught_up = due
            .into_iter()
            .filter(|&connection| self.has_caught_up_received(connection));
        self.ask_anew(caught_up)
    }

    /// A have for each of `connections` that is attached, to send.
    fn ask_anew(&self, connections: impl IntoIterator<Item = ConnectionKey>) -> Vec<(ConnectionKey, ConnectionEvent)> {
        connections
            .into_iter()
            .filter(|connection| self.connections.attached.contains_key(connection))
            .map(|connection| (connection, ConnectionEvent::AskAnew(self.have())))
            .collect()
    }

    /// The next part of catch-up for the other end of `connection` (D3162): the steps `theirs` lacks, in the order
    /// the store keeps them, after the first `sent` of them. When the rest fits one part, the connection is subscribed
    /// with it, so that it is sent every step delivered from now on. Reading pages through what the store gives.
    ///
    /// # Errors
    ///
    /// When the store cannot be read.
    pub fn catch_up(&mut self, connection: ConnectionKey, theirs: &Have, sent: usize) -> Result<CatchUpPart, S::Error> {
        let lacking = self.replica.store().missing_from(&theirs.steps)?;
        let mut rest = lacking.into_iter().skip(sent).peekable();
        let mut part: Vec<SealedStep> = Vec::new();
        let mut bytes = 0;
        while let Some(step) =
            rest.next_if(|step| part.is_empty() || (part.len() < PART_STEPS && bytes + step.bytes.len() <= PART_BYTES))
        {
            bytes += step.bytes.len();
            part.push(step);
        }
        if rest.peek().is_some() {
            return Ok(CatchUpPart::Steps(part));
        }
        self.connections.subscribe(connection);
        Ok(CatchUpPart::LastSteps(part))
    }

    /// Takes in a sealed step from another device, or from no connection when `from` is `None`, unsealed here, as a
    /// connection never unseals (D3160), at `now`, and says in one output what goes to which window and connection
    /// (D3094): the steps the kernel delivered, and so stored, only (D3050), as each window's text event, and to every
    /// connection subscribed but the one that brought each. It settles too: a live session whose claim lost to one
    /// these steps delivered ends (D3102), its window told `named` and `waiting`, its result in `made` and to every
    /// connection subscribed, after the steps passed on. When the store fails part way, the steps delivered before
    /// still go out, the opening no longer closes cleanly, and the document closes (D3093).
    ///
    /// A step that waits in the causal buffer counts in the buffer share of the connection that brought it first; one
    /// from no connection counts in none. When a connection's buffer share is full, what it brought that waits is
    /// dropped and it is asked anew (D3163), as are the connections that brought one of those steps again.
    ///
    /// # Errors
    ///
    /// When the bytes are not a step this build reads, or it has more parents than the limit (D3163): nothing goes
    /// out.
    pub fn receive(
        &mut self,
        from: Option<ConnectionKey>,
        sealed: &SealedStep,
        now: HostNow,
    ) -> Result<HostOutput, StepRefusal> {
        let Ok(step) = sealed.unseal() else {
            // Untrusted input (coding standards §6): said without its bytes.
            tracing::warn!("a step from another device could not be unsealed and is refused");
            return Err(StepRefusal::Malformed);
        };
        if OverLimit::check_parents(step.parents.len()).is_err() {
            tracing::warn!("a step from another device has more parents than the limit and is refused");
            return Err(StepRefusal::Limit);
        }
        let waited = self.replica.is_waiting(step.id);
        let locks_before = self.replica.acknowledged().locks;
        let delivered = match self.replica.receive(step, &Counts::of(self.signed_in.as_ref())) {
            Ok(delivered) => delivered,
            Err(ReceiveError { delivered, .. }) => {
                // Neither the error nor the document is logged: the error names the document's file (§6).
                tracing::warn!("a step from another device could not be stored; the document closes");
                self.write_failed = true;
                delivered
            }
        };
        self.keep_who_also_wrote(delivered.len());
        let bringers: Vec<Vec<ConnectionKey>> = delivered
            .iter()
            .map(|&id| {
                let mut bringers = self.buffer_shares.bringers(Waiting::Step(id));
                if id == sealed.id {
                    bringers.extend(from);
                }
                bringers
            })
            .collect();
        self.buffer_shares
            .delivered(delivered.iter().copied().map(Waiting::Step));
        // A connection detached has no buffer share: what it brought waits for no one, as from no connection.
        let asked_anew = match from {
            Some(from) if self.is_attached(from) && self.replica.is_waiting(sealed.id) => {
                self.keep_waiting(from, Waiting::Step(sealed.id), sealed.bytes.len(), waited, now)
            }
            _ => Vec::new(),
        };
        let steps = self.sealed_as_stored(&delivered, &bringers, sealed);
        // What the step delivered goes on to the other connections; then the finishing step (D3094).
        let mut connections = self.to_connections_brought(&steps);
        connections.extend(asked_anew);
        // Lock entries that waited for these steps are delivered with them, and go on too (Taiga #1060).
        let locks_delivered = self.locks_delivered_since(&locks_before);
        self.buffer_shares
            .delivered(locks_delivered.iter().copied().map(Waiting::Lock));
        connections.extend(self.locks_to_subscribed(None, &locks_delivered));
        if self.delivered_a_release(&locks_delivered) && self.acknowledgements.release_taken_in(now) {
            connections.extend(self.send_own_acknowledgement(now));
        }
        let mut output = HostOutput {
            connections,
            ..HostOutput::default()
        };
        if !locks_delivered.is_empty() {
            self.release_dead_claims(&mut output, now);
        }
        let output = self.finish(output, now, ShownTextChange::Any { cause: None });
        Ok(output)
    }

    /// Keeps that `from` brought the step or lock entry `id` of `bytes` sealed bytes, which waits in the causal buffer
    /// or the lock stream's since `now`, and was waiting already if `waited`; drops `from`'s buffer share once it is
    /// full, and says which connections are asked anew. Steps and lock entries count in the same share (D3163, Taiga
    /// #1060).
    pub(super) fn keep_waiting(
        &mut self,
        from: ConnectionKey,
        id: Waiting,
        bytes: usize,
        waited: bool,
        now: HostNow,
    ) -> Vec<(ConnectionKey, ConnectionEvent)> {
        if waited {
            self.buffer_shares.brought_again(from, id);
            return Vec::new();
        }
        if !self.buffer_shares.brought(from, id, bytes, now.wall_seconds) {
            return Vec::new();
        }
        // Not the connection's address: said at info, as an honest peer fills its share only when what its steps
        // follow is slow to come over another connection.
        tracing::info!(
            "a connection's share of the causal buffer is full: its steps that wait are dropped and asked for again"
        );
        let mut asked = self.drop_buffer_share(from);
        asked.extend(self.ask_anew([from]));
        asked
    }

    #[cfg(test)]
    /// `steps` for every connection subscribed but `from`, in the order they attached: what passing on does with
    /// steps one connection brought, for the tests.
    #[must_use]
    pub(super) fn to_connections(
        &self,
        steps: &[SealedStep],
        from: Option<ConnectionKey>,
    ) -> Vec<(ConnectionKey, ConnectionEvent)> {
        let brought: Vec<(SealedStep, Vec<ConnectionKey>)> = steps
            .iter()
            .map(|step| (step.clone(), from.into_iter().collect()))
            .collect();
        self.to_connections_brought(&brought)
    }

    /// `steps`, in their order, for every connection subscribed, each step but to the connections that brought it
    /// (D3162). A connection all of whose steps it brought itself is sent nothing.
    fn to_connections_brought(
        &self,
        steps: &[(SealedStep, Vec<ConnectionKey>)],
    ) -> Vec<(ConnectionKey, ConnectionEvent)> {
        self.connections
            .attached
            .iter()
            .filter(|(_, attached)| attached.subscribed)
            .filter_map(|(&key, _)| {
                let theirs: Vec<SealedStep> = steps
                    .iter()
                    .filter(|(_, bringers)| !bringers.contains(&key))
                    .map(|(step, _)| step.clone())
                    .collect();
                (!theirs.is_empty()).then_some((key, ConnectionEvent::Steps(theirs)))
            })
            .collect()
    }

    /// What goes to which connection for what this device made, in the order made: each step and lock entry, sealed
    /// as the store keeps it (D3160), to every connection subscribed, as it was stored before it was delivered
    /// (D3050). Steps made one after another go in one event, as do lock entries. A step the store cannot give is
    /// said and left out, as when passing on.
    pub(super) fn made_to_connections(&self, made: &[MadeHere]) -> Vec<(ConnectionKey, ConnectionEvent)> {
        let mut runs: Vec<ConnectionEvent> = Vec::new();
        for item in made {
            match (item, runs.last_mut()) {
                (MadeHere::Step(step), Some(ConnectionEvent::Steps(run))) => run.extend(self.stored(step.id)),
                (MadeHere::Step(step), _) => {
                    runs.push(ConnectionEvent::Steps(self.stored(step.id).into_iter().collect()));
                }
                (MadeHere::Lock(entry), Some(ConnectionEvent::Locks(run))) => run.entries.push(SealedLock::seal(entry)),
                (MadeHere::Lock(entry), _) => runs.push(ConnectionEvent::Locks(LockEntries {
                    entries: vec![SealedLock::seal(entry)],
                    floor: None,
                })),
            }
        }
        runs.iter()
            .filter(|event| !matches!(event, ConnectionEvent::Steps(steps) if steps.is_empty()))
            .flat_map(|event| self.to_subscribed(None, event))
            .collect()
    }

    /// The steps `delivered`, sealed as the store keeps them (D3160), each with the connections that brought it, at
    /// its place in `bringers`: `received` itself when it alone was delivered, else each read from the store, as steps
    /// that waited in the causal buffer came in other frames. One the store cannot give is said and left out: the
    /// other end catches it up when it next connects.
    fn sealed_as_stored(
        &self,
        delivered: &[Dot],
        bringers: &[Vec<ConnectionKey>],
        received: &SealedStep,
    ) -> Vec<(SealedStep, Vec<ConnectionKey>)> {
        if delivered == [received.id] {
            return vec![(received.clone(), bringers[0].clone())];
        }
        delivered
            .iter()
            .zip(bringers)
            .filter_map(|(&id, bringers)| Some((self.stored(id)?, bringers.clone())))
            .collect()
    }

    /// The step `id`, sealed as the store keeps it; said and `None` when the store cannot give it.
    fn stored(&self, id: Dot) -> Option<SealedStep> {
        let stored = self.replica.store().step(id).ok().flatten();
        if stored.is_none() {
            tracing::warn!("a step could not be read from the store to be passed on");
        }
        stored
    }
}

#[cfg(test)]
mod tests;

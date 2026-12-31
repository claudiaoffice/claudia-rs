//! The document host's core, for connections to other devices (Taiga #1059, D3162): attaching one, catch-up in parts
//! from the store, taking in steps, and passing on what was kept (D3265), read or not, to
//! every other connection subscribed (P2P design, decision 7). What "connected" or "apart" means is not decided here
//! (Taiga #1063): the core keeps each connection's two first haves and whether the other said caught up.

use std::collections::BTreeSet;

use claudia_core::people::Writers;
use claudia_core::replication::{Dot, OpeningId, ReceiveError, Received, Replica};
use claudia_core::storage::{DroppedForGood, EntryHash, Envelope, KeepError, Keeper, SealedOpening, SealedStep, Store};

#[cfg(doc)]
use super::buffer_shares::ASK_ANEW_AFTER;
use super::buffer_shares::Waiting;
use super::document::Document;
use super::{DocumentHost, HostNow, HostOutput, MadeHere, ShownTextChange};
use crate::host::connections::{
    CatchUpPart, ConnectionEvent, ConnectionKey, FirstHaves, Have, LockEntries, PART_BYTES, PART_STEPS, StepRefusal,
    ToPeer,
};
use crate::program::DocumentId;

mod attached;

pub use attached::AttachedConnections;
pub(super) use attached::BeforeMeeting;

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// What this end keeps (D3265), delivered or not: its steps, and its lock entries, pruned ones included.
    #[must_use]
    pub fn have(&self) -> Have {
        let keeper = self.keeper();
        Have {
            steps: keeper.steps().clone(),
            locks: keeper.locks().clone(),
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

    /// Attaches a connection that leads `to` a device at `now`, not yet subscribed: its key, this end's first have, and what attaching gave.
    /// Before a meeting that is to be decided, the live session ends first, so that the first have holds every word written
    /// until then (Taiga #1063).
    pub fn attach_connection(&mut self, to: ToPeer, now: HostNow) -> (ConnectionKey, Have, HostOutput) {
        let output = self.end_live_before_meeting(now);
        let have = self.have();
        let connection = self.connections.attach(to, have.clone());
        if self.not_delivered() > 0 {
            self.asking.begin(now);
        }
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
    /// each, so that this device counts the document met, as for a caught up that comes later.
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

    /// Keeps that the other end of `connection` said caught up, at `now`: its catch-up is taken in. The device is connected (D3164), the document has
    /// met another device, and the first connection to catch up after the device was apart decides (Taiga #1063), on the
    /// first haves of the first connection to that device (D3182).
    pub fn caught_up_received(&mut self, connection: ConnectionKey, now: HostNow) -> HostOutput {
        let was_connected = self.connected();
        if !self.connections.has(connection) {
            return HostOutput::default();
        }
        self.connections.caught_up_received(connection);
        if !self.named_and_lacking.is_empty() {
            // It may have them, and was not asked while it caught up.
            self.asking_for_keys.begin(now);
        }
        let was_dropped = self.connections.take_dropped(connection);
        let asked = self.ask_anew(was_dropped.then_some(connection));
        let mut output = HostOutput {
            connections: asked,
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

    /// How many steps wait, for the one before them in their opening or, kept, for others they follow.
    #[cfg(test)]
    pub(crate) fn waiting_steps(&self) -> usize {
        let undelivered = self.replica().map_or(0, |replica| replica.history().buffered());
        self.keeper().waiting() + undelivered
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
        self.forget_meetings_judged();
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
        let keeper = self.keeper_mut();
        keeper.drop_waiting(&taken.steps);
        keeper.drop_waiting_locks(&taken.locks);
        self.ask_anew(taken.ask_anew)
    }

    /// A have for each connection whose steps or lock entries have waited [`ASK_ANEW_AFTER`] by `now`, or as long again
    /// since it was asked, and for each that brought one of them again: a step lost on a connection that stays up is
    /// sent again so (D3162, Taiga #1201). When what is kept waits for something not here, every connection is asked, a few times
    /// (D3265). Only those whose other end said caught up: before, a have follows each
    /// frame of catch-up anyway, and one more would start a second round of parts.
    pub(super) fn ask_anew_for_waiting(&mut self, now: HostNow) -> Vec<(ConnectionKey, ConnectionEvent)> {
        let mut due = self.buffer_shares.ask_anew_due(now.wall_seconds);
        due.retain(|&connection| {
            self.has_caught_up_received(connection) && self.connections.is_worth_asking(connection)
        });
        if self.asking.is_due(now) {
            due.extend(self.connections.caught_up());
        }
        self.ask_anew(due)
    }

    /// A have for each of `connections` that is attached, to send.
    pub(super) fn ask_anew(
        &self,
        connections: impl IntoIterator<Item = ConnectionKey>,
    ) -> Vec<(ConnectionKey, ConnectionEvent)> {
        connections
            .into_iter()
            .filter(|connection| self.connections.attached.contains_key(connection))
            .map(|connection| (connection, ConnectionEvent::AskAnew(self.have())))
            .collect()
    }

    /// The next part of catch-up for the other end of `connection` (D3162): the steps `theirs` lacks, in the order they were kept, in one
    /// pass that begins when `sent` is 0 and goes on after what was sent. It never goes back: the other end may pass over what it
    /// was sent, and would be sent the same for ever (D3274). When the rest fits one part, the connection is subscribed
    /// with it, so that it is sent every step kept from now on.
    ///
    /// # Errors
    ///
    /// When the store cannot be read.
    pub fn catch_up(&mut self, connection: ConnectionKey, theirs: &Have, sent: usize) -> Result<CatchUpPart, S::Error> {
        let theirs = &self.with_what_it_drops(connection, theirs.clone());
        let attached = self.connections.attached.get(&connection);
        let from = attached.filter(|_| sent > 0).map_or(0, |attached| attached.offered);
        let (mut part, mut bytes, mut offered) = (Vec::new(), 0, from);
        let mut is_last = true;
        // The creating step first, wherever it stands here: a first copy takes nothing before it, and in a file that somebody changed it can have
        // come again after others. One that comes during the pass is the last here, and goes last.
        let creating = if from == 0 {
            let creating = self.folder.id().map(DocumentId::creating_step);
            creating.filter(|&id| self.keeper().steps().contains(id))
        } else {
            attached.and_then(|attached| attached.offered_first)
        };
        let others = self.keeper().kept_from(0).filter(|&id| Some(id) != creating);
        for id in creating.into_iter().chain(others).skip(from) {
            if !theirs.steps.contains(id)
                && let Some(step) = self.store().step(id)?
            {
                if !part.is_empty() && (part.len() >= PART_STEPS || bytes + step.bytes.len() > PART_BYTES) {
                    is_last = false;
                    break;
                }
                bytes += step.bytes.len();
                part.push(step);
            }
            offered += 1;
        }
        if let Some(attached) = self.connections.attached.get_mut(&connection) {
            attached.offered = offered;
            attached.offered_first = creating;
        }
        if !is_last {
            return Ok(CatchUpPart::Steps(part));
        }
        self.connections.subscribe(connection);
        Ok(CatchUpPart::LastSteps(part))
    }

    /// How many of the steps offered to each connection in the pass going on `dropped` made.
    pub(super) fn offered_of(&self, dropped: &[DroppedForGood]) -> Vec<(ConnectionKey, usize)> {
        let goes = |id: &Dot| dropped.contains(&DroppedForGood::Opening(id.opening));
        let going_on = self
            .connections
            .attached
            .iter()
            .filter(|(_, attached)| attached.offered > 0);
        going_on
            .map(|(&connection, attached)| {
                let first = attached.offered_first;
                let others = self.keeper().kept_from(0).filter(|&id| Some(id) != first);
                let offered = first.into_iter().chain(others).take(attached.offered);
                (connection, offered.filter(goes).count())
            })
            .collect()
    }

    /// `theirs`, a have of the other end of `connection`, with what it dropped for good as if it were there.
    pub(crate) fn with_what_it_drops(&self, connection: ConnectionKey, theirs: Have) -> Have {
        self.connections.with_what_it_drops(connection, theirs)
    }

    /// The records of `openings`, which go before the first thing each made; none of one that needs no record.
    ///
    /// # Errors
    ///
    /// When the store cannot be read.
    pub fn opening_records(&self, openings: &[OpeningId]) -> Result<Vec<SealedOpening>, S::Error> {
        let store = self.store();
        let records = openings.iter().map(|&opening| store.opening(opening));
        records.filter_map(Result::transpose).collect()
    }

    /// Takes in a sealed step from another device, or from no connection when `from` is `None`, unsealed here, as a
    /// connection never unseals (D3160), at `now`, and says in one output what goes to which window and connection
    /// (D3094): the steps kept now go to every connection subscribed but those that brought each, as they came; those
    /// delivered now, as each window's text event (D3265). It settles too: a live session whose claim lost to one
    /// these steps delivered ends (D3102), its window told `named` and `waiting`, its result in `made` and to every
    /// connection subscribed, after the steps passed on. When the store fails part way, the steps kept before
    /// still go out, the opening no longer closes cleanly, and the document closes (D3093).
    ///
    /// While the document is locked, the steps are kept and passed on unread, and nothing else happens (D3188).
    ///
    /// A step that waits for the one before it in its opening counts in the buffer share of the connection that brought it
    /// first; one from no connection counts in none. When a connection's buffer share is full, what it brought that waits is
    /// dropped and it is asked anew (D3163), as are the connections that brought one of those steps again.
    ///
    /// # Errors
    ///
    /// When the bytes are not a step this build reads: nothing goes out. How many parents one has is no reason, as a locked
    /// document can't tell: one with more than the limit is delivered nowhere (D3267).
    pub fn receive(
        &mut self,
        from: Option<ConnectionKey>,
        sealed: &SealedStep,
        now: HostNow,
    ) -> Result<HostOutput, StepRefusal> {
        let envelope = self.keeper().read_step(sealed).ok();
        let waits = |keeper: &Keeper<S>| envelope.is_some_and(|envelope| keeper.waits(&envelope));
        let waited = waits(self.keeper());
        let received = self.take_in(from, sealed)?;
        if !received.kept.is_empty() {
            self.has_changed(now);
        }
        let kept = &received.kept;
        let undelivered = |replica: &Replica<S>| kept.iter().any(|&id| replica.history().is_undelivered(id));
        self.ask_for_what_waits(self.replica().is_some_and(undelivered), now);
        self.keep_who_also_wrote_as_delivered(&received);
        let bringers: Vec<Vec<ConnectionKey>> = kept
            .iter()
            .map(|&id| {
                let mut bringers = self.buffer_shares.bringers(Waiting::Step(id));
                if id == sealed.id {
                    bringers.extend(from);
                }
                bringers
            })
            .collect();
        for &bringer in bringers.iter().flatten() {
            self.connections.brought_something(bringer);
        }
        let dropped = self.keeper().just_dropped().to_vec();
        self.buffer_shares
            .kept(kept.iter().chain(&dropped).copied().map(Waiting::Step));
        // A connection detached has no buffer share: what it brought waits for no one, as from no connection.
        let asked_anew = match from {
            Some(from) if self.is_attached(from) && waits(self.keeper()) => {
                let hash = envelope.map_or([0; 32], |envelope| envelope.hash);
                self.keep_waiting(from, (Waiting::Step(sealed.id), hash), sealed.bytes.len(), waited, now)
            }
            _ => Vec::new(),
        };
        let steps = self.sealed_as_stored(kept, &bringers, sealed);
        // What was kept goes on to the other connections; then the finishing step (D3094).
        let mut connections = self.to_connections_brought(&steps);
        connections.extend(asked_anew);
        let mut output = HostOutput {
            connections,
            ..HostOutput::default()
        };
        self.follow_a_delivery(&received, &mut output, now);
        let output = self.finish(output, now, ShownTextChange::Any { cause: None });
        Ok(output)
    }

    /// Takes in the step `sealed`: read, as somebody is signed in, or only kept. When the store fails, the document closes.
    fn take_in(&mut self, from: Option<ConnectionKey>, sealed: &SealedStep) -> Result<Received, StepRefusal> {
        // Untrusted input (coding standards §6): said without its bytes.
        let malformed = |_| {
            tracing::warn!("a step from another device could not be unsealed and is refused");
            StepRefusal::Malformed
        };
        if self.is_empty_and_not_begun_by(sealed.id) {
            tracing::debug!("a step that came before the document's creating step is passed over");
            return Ok(Received::default());
        }
        let envelope = match self.keeper().read_step(sealed) {
            Ok(envelope) => envelope,
            Err(error) if self.sealing.is_none() => return Err(malformed(error)),
            Err(_) => {
                // An honest device can have it from a file that somebody changed (D3274). Not above debug: a device could fill the log with them.
                tracing::debug!("a step from another device is none, and is passed over");
                return Ok(Received::default());
            }
        };
        let is_here = self.keeper().steps().contains(envelope.id) || self.keeper().waits(&envelope);
        if !is_here && !self.takes_of(from, envelope.id.opening, sealed.bytes.len()) {
            return Ok(Received::default());
        }
        if self.replica().is_none_or(|replica| !replica.can_deliver_sealed(sealed)) {
            self.keep_the_meeting_of(envelope.id);
        }
        if self.write_failed {
            // Nothing would say who brought it.
            return Ok(Received::default());
        }
        let received = if let Document::Unlocked(signed_in) = &mut self.document {
            let counts = Writers::new(&signed_in.people, Some(signed_in.user));
            let received = signed_in.replica.receive_sealed(sealed.clone(), &counts);
            received.map_err(|ReceiveError { received, .. }| received)
        } else {
            only_kept(self.keeper_mut().keep_step(envelope, sealed.clone()))
        };
        Ok(received.unwrap_or_else(|received| {
            // Neither the error nor the document is logged: the error names the document's file (§6).
            tracing::warn!("a step from another device could not be stored; the document closes");
            self.write_failed = true;
            received
        }))
    }

    /// Follows, at `now`, whether anything kept waits for what it follows, and whether some of it is `new`.
    pub(super) fn ask_for_what_waits(&mut self, new: bool, now: HostNow) {
        if self.not_delivered() == 0 {
            self.asking.end();
        } else if new {
            self.asking.begin(now);
        }
    }

    /// Lets go of the claims that waited for a step as the first meeting left them to be let go, once they are delivered.
    pub(super) fn settle_what_waited(&mut self, output: &mut HostOutput, now: HostNow) {
        if !self.met.to_let_go.is_empty() {
            self.settle_what_was_met(output, now);
        }
    }

    /// How many steps and lock entries are kept and lack a step or lock entry they follow, as far as is known: while the document is locked,
    /// nothing is. Those that wait to be known by whom they are are none of them, as asking for steps doesn't help.
    pub(super) fn not_delivered(&self) -> usize {
        self.replica().map_or(0, Replica::lacking)
    }

    /// The lock entries that are kept and wait for what they follow, as [`not_delivered`](Self::not_delivered) counts them.
    pub(super) fn undelivered_locks(&self) -> BTreeSet<Dot> {
        self.replica()
            .map_or_default(|replica| replica.undelivered_locks().collect())
    }

    /// Keeps that `from` brought the step or lock entry `id` of `bytes` sealed bytes, which waits for the one before it in its
    /// opening since `now`, and was waiting already if `waited`; drops `from`'s buffer share once it is
    /// full, and says which connections are asked anew. Steps and lock entries count in the same share (D3163, Taiga
    /// #1060).
    pub(super) fn keep_waiting(
        &mut self,
        from: ConnectionKey,
        id: (Waiting, EntryHash),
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
        tracing::info!("a connection's buffer share is full: its steps that wait are dropped and asked for again");
        let mut asked = self.drop_buffer_share(from);
        if self.connections.asks_after_a_drop(from) {
            asked.extend(self.ask_anew([from]));
        }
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
                (MadeHere::Lock(entry), Some(ConnectionEvent::Locks(run))) => {
                    run.entries.extend(self.sealed_locks(&[entry.id]));
                }
                (MadeHere::Lock(entry), _) => runs.push(ConnectionEvent::Locks(LockEntries {
                    entries: self.sealed_locks(&[entry.id]),
                    floor: None,
                })),
            }
        }
        runs.iter()
            .filter(|event| match event {
                ConnectionEvent::Steps(steps) => !steps.is_empty(),
                ConnectionEvent::Locks(locks) => !locks.entries.is_empty(),
                _ => true,
            })
            .flat_map(|event| self.to_subscribed(None, event))
            .collect()
    }

    /// The steps `kept`, sealed as the store keeps them (D3160), each with the connections that brought it, at
    /// its place in `bringers`: `received` itself when it alone was kept, else each read from the store, as steps
    /// that waited came in other frames. One the store cannot give is said and left out: the
    /// other end catches it up when it next connects.
    fn sealed_as_stored(
        &self,
        kept: &[Dot],
        bringers: &[Vec<ConnectionKey>],
        received: &SealedStep,
    ) -> Vec<(SealedStep, Vec<ConnectionKey>)> {
        let is_it = |envelope: Envelope| self.keeper().just_kept(&envelope);
        if kept == [received.id] && self.keeper().read_step(received).is_ok_and(is_it) {
            return vec![(received.clone(), bringers[0].clone())];
        }
        kept.iter()
            .zip(bringers)
            .filter_map(|(&id, bringers)| Some((self.stored(id)?, bringers.clone())))
            .collect()
    }

    /// The step `id`, sealed as the store keeps it; said and `None` when the store cannot give it.
    fn stored(&self, id: Dot) -> Option<SealedStep> {
        let stored = self.store().step(id).ok().flatten();
        if stored.is_none() {
            tracing::warn!("a step could not be read from the store to be passed on");
        }
        stored
    }
}

/// What the keeper alone `kept`, as a replica says it: nothing is delivered. What was kept before the store failed is the error.
pub(super) fn only_kept<E>(kept: Result<Vec<Dot>, KeepError<E>>) -> Result<Received, Received> {
    let received = |kept| Received {
        kept,
        ..Received::default()
    };
    match kept {
        Ok(kept) => Ok(received(kept)),
        Err(KeepError { kept, .. }) => Err(received(kept)),
    }
}

#[cfg(test)]
mod tests;

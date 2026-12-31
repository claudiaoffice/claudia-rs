//! Which connections are attached to a document host, and what it keeps of each: the two first haves, and what the other end
//! was sent and said.

use std::collections::{BTreeMap, BTreeSet};

use claudia_core::replication::{Dot, OpeningId, VersionVector};
use claudia_core::storage::DROPPED_LIMIT;

use claudia_encrypt::DeviceId;

use crate::host::connections::{ConnectionKey, FirstHaves, Have, ToPeer};

/// The connections attached to a document host, and those a first replica's document host attached before its
/// document came, which the document host takes over as they stand (Taiga #1062, D3191).
#[derive(Debug, Default)]
pub struct AttachedConnections {
    /// The key the next connection attached gets: keys are never given twice in one document host, nor before it in
    /// the first replica's that handed it its connections.
    next: u64,
    pub(super) attached: BTreeMap<ConnectionKey, Attached>,
    /// Those that attached before the document had met another device.
    in_first_meeting: BTreeMap<ConnectionKey, BeforeMeeting>,
    /// The lock entries that were here as the first connection attached, also once it is gone; `None` before.
    locks_before_any: Option<VersionVector>,
    /// Of the meeting going on with each device, the first connection that has both first haves, with them, also once it is
    /// gone: the meeting is judged by them (D3182), whichever connection to the device is caught up first.
    meetings: BTreeMap<DeviceId, (ConnectionKey, FirstHaves)>,
    /// Those that brought something that was dropped before their other end said caught up: they are asked for it once it did.
    dropped: BTreeSet<ConnectionKey>,
}

impl AttachedConnections {
    /// Attaches a connection that leads `to` a device, not yet subscribed, to which this end's first have is `ours`: its key. It
    /// belongs to the meeting going on with that device while another connection to it is attached, or when it replaces one,
    /// which may be gone already. Otherwise a new meeting begins: what was typed since the last connection was typed apart.
    pub(crate) fn attach(&mut self, to: ToPeer, ours: Have) -> ConnectionKey {
        let key = ConnectionKey(self.next);
        self.next += 1;
        self.locks_before_any.get_or_insert_with(|| ours.locks.clone());
        if !to.replaces_one && !self.attached.values().any(|attached| attached.device == to.device) {
            self.meetings.remove(&to.device);
        }
        let attached = Attached {
            device: to.device,
            ours,
            theirs: None,
            subscribed: false,
            subscribed_to_people: false,
            caught_up_received: false,
            offered: 0,
            offered_first: None,
            drops: VersionVector::default(),
            asks: 0,
        };
        self.attached.insert(key, attached);
        key
    }

    /// Keeps that `connection` attached before the document had met another device, which stood as `before` says.
    pub(super) fn count_to_first_meeting(&mut self, connection: ConnectionKey, before: BeforeMeeting) {
        self.in_first_meeting.insert(connection, before);
    }

    /// What was here, and there, as the document first met another device (D3226), and how it stood: of each connection that attached
    /// before it had, and is attached still.
    pub(in crate::host::document_host) fn first_meetings(
        &self,
    ) -> impl Iterator<Item = (FirstHaves, BeforeMeeting)> + '_ {
        let connections = self.in_first_meeting.iter();
        connections.filter_map(|(connection, &before)| Some((self.attached.get(connection)?.first_haves()?, before)))
    }

    /// The meeting going on that brings `step`, which is not here, by the connection that judges it, with its first haves; and how the
    /// document stood, for the first with any device, which is asked first.
    pub(in crate::host::document_host) fn meeting_that_brings(
        &self,
        step: Dot,
    ) -> Option<(ConnectionKey, FirstHaves, Option<BeforeMeeting>)> {
        let mut firsts = self.in_first_meeting.iter().filter_map(|(&connection, &before)| {
            let first = self.attached.get(&connection)?.first_haves()?;
            Some((connection, first, Some(before)))
        });
        let mut meetings = self.meetings.values();
        firsts.find(|(_, first, _)| first.brought(step)).or_else(|| {
            let (connection, first) = meetings.find(|(_, first)| first.brought(step))?;
            Some((*connection, first.clone(), None))
        })
    }

    /// Whether any attached before the document had met another device, and is attached still.
    pub(in crate::host::document_host) fn any_in_first_meeting(&self) -> bool {
        !self.in_first_meeting.is_empty()
    }

    /// Whether any is attached.
    pub(in crate::host::document_host) fn any(&self) -> bool {
        !self.attached.is_empty()
    }

    /// How far the lock entries of each opening were here before any connection attached, so that none brought them, nor one that is
    /// gone.
    pub(in crate::host::document_host) fn locks_before_any(&self) -> impl Iterator<Item = Dot> + '_ {
        self.locks_before_any.iter().flat_map(VersionVector::lasts)
    }

    /// The device `connection` leads to, while it is attached.
    pub(in crate::host::document_host) fn device(&self, connection: ConnectionKey) -> Option<DeviceId> {
        self.attached.get(&connection).map(|attached| attached.device)
    }

    /// Whether `connection` is attached.
    pub(crate) fn has(&self, connection: ConnectionKey) -> bool {
        self.attached.contains_key(&connection)
    }

    /// Keeps `theirs` as the other end's first have of `connection`; a later one is passed over.
    pub(crate) fn keep_first_have(&mut self, connection: ConnectionKey, theirs: Have) {
        let Some(attached) = self.attached.get_mut(&connection).filter(|one| one.theirs.is_none()) else {
            return;
        };
        let first = FirstHaves {
            ours: attached.ours.clone(),
            theirs: theirs.clone(),
        };
        attached.theirs = Some(theirs);
        let earlier = self.meetings.get(&attached.device);
        if earlier.is_none_or(|&(earlier, _)| connection < earlier) {
            self.meetings.insert(attached.device, (connection, first));
        }
    }

    /// The first haves by which the meeting over `connection` is judged, those of the first connection to its device; `None`
    /// before its other end's first have came.
    pub(in crate::host::document_host) fn judging(&self, connection: ConnectionKey) -> Option<FirstHaves> {
        let attached = self.attached.get(&connection)?;
        let own = attached.first_haves()?;
        let first = self.meetings.get(&attached.device);
        Some(first.map_or(own, |(_, first)| first.clone()))
    }

    /// The first haves of the meetings going on, one for each device.
    pub(in crate::host::document_host) fn meetings_going_on(&self) -> impl Iterator<Item = &FirstHaves> + '_ {
        self.meetings.values().map(|(_, first)| first)
    }

    /// The meetings going on are decided: what comes over the connections attached now belongs to none of them.
    pub(in crate::host::document_host) fn meetings_decided(&mut self) {
        self.meetings.clear();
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

    /// Keeps that the other end of `connection` dropped `openings` for good: as many as a device remembers.
    pub(crate) fn drops(&mut self, connection: ConnectionKey, openings: &[OpeningId]) {
        if let Some(attached) = self.attached.get_mut(&connection) {
            let openings = openings.iter().take(DROPPED_LIMIT);
            let all_of = |&opening| Dot {
                opening,
                counter: u64::MAX,
            };
            attached.drops = openings.map(all_of).collect();
        }
    }

    /// `theirs`, a have of the other end of `connection`, with what it dropped as if it were there.
    pub(crate) fn with_what_it_drops(&self, connection: ConnectionKey, mut theirs: Have) -> Have {
        if let Some(attached) = self.attached.get(&connection) {
            theirs.steps.join(&attached.drops);
            theirs.locks.join(&attached.drops);
        }
        theirs
    }

    /// Of what was offered to each connection, so many fewer steps are here now.
    pub(crate) fn offered_fewer(&mut self, fewer: &[(ConnectionKey, usize)]) {
        for (connection, fewer) in fewer {
            if let Some(attached) = self.attached.get_mut(connection) {
                attached.offered = attached.offered.saturating_sub(*fewer);
            }
        }
    }

    /// The connections subscribed to people records and key slots, in the order they attached.
    pub(in crate::host::document_host) fn subscribed_to_people(&self) -> impl Iterator<Item = ConnectionKey> + '_ {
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
    pub(in crate::host::document_host) fn caught_up(&self) -> impl Iterator<Item = ConnectionKey> + '_ {
        let caught_up = self.attached.iter().filter(|(_, attached)| attached.caught_up_received);
        caught_up.map(|(&key, _)| key)
    }

    /// The connections whose other end said caught up, which are kept as not caught up from now on.
    pub(super) fn take_caught_up(&mut self) -> Vec<ConnectionKey> {
        self.attached
            .iter_mut()
            .filter_map(|(&key, attached)| std::mem::take(&mut attached.caught_up_received).then_some(key))
            .collect()
    }

    /// What `connection` brought was dropped: it is asked anew at once if its other end said caught up, which is answered; otherwise
    /// once it says so.
    pub(super) fn asks_after_a_drop(&mut self, connection: ConnectionKey) -> bool {
        let caught_up = self.attached.get(&connection).is_some_and(|one| one.caught_up_received);
        if !caught_up {
            self.dropped.insert(connection);
        }
        caught_up && self.is_worth_asking(connection)
    }

    /// `connection` brought something that is passed over for now: it is asked anew once its other end says caught up, if it didn't yet.
    pub(crate) fn asks_once_caught_up(&mut self, connection: ConnectionKey) {
        if self
            .attached
            .get(&connection)
            .is_some_and(|one| !one.caught_up_received)
        {
            self.dropped.insert(connection);
        }
    }

    /// Whether `connection`, whose other end says caught up now, brought something that was dropped before.
    pub(super) fn take_dropped(&mut self, connection: ConnectionKey) -> bool {
        self.dropped.remove(&connection)
    }

    /// Something `connection` brought was kept: it is worth asking again.
    pub(in crate::host::document_host) fn brought_something(&mut self, connection: ConnectionKey) {
        if let Some(attached) = self.attached.get_mut(&connection) {
            attached.asks = 0;
        }
    }

    /// Whether `connection` is to be asked anew, which counts.
    pub(super) fn is_worth_asking(&mut self, connection: ConnectionKey) -> bool {
        let Some(attached) = self.attached.get_mut(&connection) else {
            return false;
        };
        attached.asks = attached.asks.saturating_add(1);
        attached.asks <= ASKS_IN_VAIN
    }

    /// Forgets `connection`; one not attached is passed over.
    pub(crate) fn detach(&mut self, connection: ConnectionKey) {
        self.attached.remove(&connection);
        self.in_first_meeting.remove(&connection);
        self.dropped.remove(&connection);
    }
}

/// What a document host keeps of one connection.
#[derive(Debug)]
pub(super) struct Attached {
    /// The device at the other end.
    device: DeviceId,
    /// This end's first have, told when it attached.
    pub(super) ours: Have,
    /// The other end's first have, once it came.
    pub(super) theirs: Option<Have>,
    /// Whether it is sent every step delivered: from the last part of catch-up on.
    pub(super) subscribed: bool,
    /// Whether it is sent every people record and key slot that is new here: once it was sent those the other end lacked
    /// (D3203).
    pub(super) subscribed_to_people: bool,
    /// Whether the other end said caught up.
    pub(super) caught_up_received: bool,
    /// How many of the steps here, in their order, were gone through for it in the pass going on.
    pub(super) offered: usize,
    /// The document's creating step, if it was here as that pass began: it goes first.
    pub(super) offered_first: Option<Dot>,
    /// The openings the other end dropped for good, as it said last: it wants nothing they made.
    drops: VersionVector,
    /// How often it was asked anew since something it brought was kept.
    asks: u32,
}

/// How often a connection is asked anew in vain. What it brings may never fit what is here, as when an opening made two different
/// steps under one id (D3274): asked without end, it would send the same without end.
const ASKS_IN_VAIN: u32 = 5;

/// How a document that met no other device yet stood as a connection attached.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::host::document_host) struct BeforeMeeting {
    /// Whether the last place that has the document had been removed (D3218).
    pub(in crate::host::document_host) alone: bool,
    /// Whether, then, a crash had left typing unfinished that the first have says nothing of, as nobody was signed in.
    pub(in crate::host::document_host) typed_unseen: bool,
}

impl Attached {
    /// The two first haves, once the other's came.
    pub(super) fn first_haves(&self) -> Option<FirstHaves> {
        Some(FirstHaves {
            ours: self.ours.clone(),
            theirs: self.theirs.clone()?,
        })
    }
}

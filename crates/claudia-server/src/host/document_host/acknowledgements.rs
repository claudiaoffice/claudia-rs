//! The acknowledgements a document host knows (D3032, D3162, D3167): its own and other replicas', each kept and passed
//! on as it came, never combined. The cut prunes nothing between devices (Taiga #1060, Q9), so they are only kept and
//! passed on, ready for when pruning gets a full set of members.

use crate::host::connections::Acknowledgement;
use crate::host::document_host::HostNow;

/// The most replicas whose acknowledgement is kept (D3167): as many devices as a document can have, many times over, so
/// that another device cannot make this one keep and pass on acknowledgements without end.
pub(super) const ACKNOWLEDGED_REPLICAS: usize = 1024;

/// How long after its own acknowledgement a device may send the next one for a release it took in (D3162).
pub(super) const OWN_EVERY_SECONDS: u64 = 5;

/// The acknowledgements known, and when this device last sent its own.
#[derive(Debug, Default)]
pub(super) struct Acknowledgements {
    kept: Vec<Acknowledgement>,
    /// When this device last sent its own acknowledgement.
    own_sent: Option<HostNow>,
    /// Whether a release was taken in since, so that its own is due once [`OWN_EVERY_SECONDS`] passed.
    own_due: bool,
}

impl Acknowledgements {
    /// Keeps `acknowledgement` if it says more than the one kept of its replica, which it replaces: it holds it. One
    /// that does not hold it is dropped, as a replica's acknowledgements only grow; so is one of a replica not kept
    /// yet once [`ACKNOWLEDGED_REPLICAS`] are. Returns whether it was kept, and so is passed on (D3162, D3167).
    pub(super) fn keep(&mut self, acknowledgement: Acknowledgement) -> bool {
        let count = self.kept.len();
        match self
            .kept
            .iter_mut()
            .find(|kept| kept.replica == acknowledgement.replica)
        {
            Some(kept) if holds(&acknowledgement, kept) && *kept != acknowledgement => {
                *kept = acknowledgement;
                true
            }
            Some(_) => false,
            None if count >= ACKNOWLEDGED_REPLICAS => {
                tracing::warn!("an acknowledgement of one replica more than the limit is dropped");
                false
            }
            None => {
                self.kept.push(acknowledgement);
                true
            }
        }
    }

    /// Every acknowledgement kept, its own included once sent: what catch-up sends (D3162).
    pub(super) fn all(&self) -> Vec<Acknowledgement> {
        self.kept.clone()
    }

    /// Keeps that this device sent its own at `now`.
    pub(super) fn own_sent(&mut self, now: HostNow) {
        self.own_sent = Some(now);
        self.own_due = false;
    }

    /// The document is locked: nobody is there whose acknowledgement could be due.
    pub(super) fn locked(&mut self) {
        self.own_due = false;
    }

    /// Keeps that a release was taken in at `now`, and says whether its own acknowledgement is to be sent now; if not,
    /// it is due at [`Acknowledgements::deadline`].
    pub(super) fn release_taken_in(&mut self, now: HostNow) -> bool {
        self.own_due = true;
        self.is_own_due(now)
    }

    /// Whether its own acknowledgement is due by `now`.
    pub(super) fn is_own_due(&self, now: HostNow) -> bool {
        self.own_due && self.deadline().is_none_or(|due| due.wall_seconds <= now.wall_seconds)
    }

    /// When its own acknowledgement is due, while one is.
    pub(super) fn deadline(&self) -> Option<HostNow> {
        if !self.own_due {
            return None;
        }
        self.own_sent.map(|sent| HostNow {
            wall_seconds: sent.wall_seconds.saturating_add(OWN_EVERY_SECONDS),
        })
    }
}

/// Whether `one` holds `other`: it has every step and lock entry `other` has.
fn holds(one: &Acknowledgement, other: &Acknowledgement) -> bool {
    one.steps.includes(&other.steps) && one.locks.includes(&other.locks)
}

#[cfg(test)]
mod tests;

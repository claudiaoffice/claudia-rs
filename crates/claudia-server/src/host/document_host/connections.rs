//! The document host's core, for connections to other devices (Taiga #1059, D3162): attaching one, catch-up in parts
//! from the store, taking in steps it unseals (D3160), and passing on what was delivered, and so stored (D3050), to
//! every other connection subscribed (P2P design, decision 7). What "connected" or "apart" means is not decided here
//! (Taiga #1063): the core keeps each connection's two first haves and whether the other said caught up.

use std::collections::BTreeMap;

use claudia_core::replication::{AllowAll, Dot, ReceiveError, VersionVector};
use claudia_core::storage::{SealedStep, Store};

use super::{DocumentHost, MadeHere};
use crate::host::WindowEvent;
use crate::host::connections::{
    CatchUpPart, ConnectionEvent, ConnectionKey, FirstHaves, Have, HostEvents, PART_BYTES, PART_STEPS, StepRefusal,
};

/// The most parents of one step from another device (D3163).
const PARENTS_LIMIT: usize = 1024;

/// The connections attached to a document host.
#[derive(Debug, Default)]
pub(super) struct AttachedConnections {
    /// The key the next connection attached gets: keys are never given twice in one document host.
    next: u64,
    attached: BTreeMap<ConnectionKey, Attached>,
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
    /// Whether the other end said caught up.
    caught_up_received: bool,
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// What this end has stored and delivered (D3050). Its lock version vector stays empty in this build (Taiga
    /// #1060), which reads as lacking every lock entry: harmless while no lock entry travels.
    #[must_use]
    pub fn have(&self) -> Have {
        Have {
            steps: self.replica.history().version_vector().clone(),
            locks: VersionVector::default(),
        }
    }

    /// Attaches a connection, not yet subscribed: its key, and this end's first have.
    pub fn attach_connection(&mut self) -> (ConnectionKey, Have) {
        let connections = &mut self.connections;
        let key = ConnectionKey(connections.next);
        connections.next += 1;
        let have = self.have();
        self.connections.attached.insert(
            key,
            Attached {
                ours: have.clone(),
                theirs: None,
                subscribed: false,
                caught_up_received: false,
            },
        );
        (key, have)
    }

    /// Keeps `theirs` as the other end's first have of `connection`; a later one is passed over.
    pub fn keep_first_have(&mut self, connection: ConnectionKey, theirs: Have) {
        if let Some(attached) = self.connections.attached.get_mut(&connection) {
            attached.theirs.get_or_insert(theirs);
        }
    }

    /// The two first haves of `connection`, once the other's came (Taiga #1063).
    #[must_use]
    pub fn first_haves(&self, connection: ConnectionKey) -> Option<FirstHaves> {
        let attached = self.connections.attached.get(&connection)?;
        Some(FirstHaves {
            ours: attached.ours.clone(),
            theirs: attached.theirs.clone()?,
        })
    }

    /// Keeps that the other end of `connection` said caught up.
    pub fn caught_up_received(&mut self, connection: ConnectionKey) {
        if let Some(attached) = self.connections.attached.get_mut(&connection) {
            attached.caught_up_received = true;
        }
    }

    /// Whether the other end of `connection` said caught up.
    #[must_use]
    pub fn has_caught_up_received(&self, connection: ConnectionKey) -> bool {
        self.connections
            .attached
            .get(&connection)
            .is_some_and(|attached| attached.caught_up_received)
    }

    /// How many connections are attached.
    #[cfg(test)]
    pub(crate) fn attached_connections(&self) -> usize {
        self.connections.attached.len()
    }

    /// Detaches `connection`: it is sent nothing more. One not attached is passed over.
    pub fn detach_connection(&mut self, connection: ConnectionKey) {
        self.connections.attached.remove(&connection);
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
        if let Some(attached) = self.connections.attached.get_mut(&connection) {
            attached.subscribed = true;
        }
        Ok(CatchUpPart::LastSteps(part))
    }

    /// Takes in a sealed step from another device, or from no connection when `from` is `None`, unsealed here, as a
    /// connection never unseals (D3160), and says what goes to which window and connection: the steps the kernel
    /// delivered, and so stored, only (D3050), to every window, and to every connection subscribed but the one it came
    /// from. When the store fails part way, the steps delivered before still go out, the opening no longer closes
    /// cleanly, and the document closes (D3093).
    ///
    /// # Errors
    ///
    /// When the bytes are not a step this build reads, or it has more parents than the limit (D3163): nothing goes
    /// out.
    pub fn receive(&mut self, from: Option<ConnectionKey>, sealed: &SealedStep) -> Result<HostEvents, StepRefusal> {
        let Ok(step) = sealed.unseal() else {
            // Untrusted input (coding standards §6): said without its bytes.
            tracing::warn!("a step from another device could not be unsealed and is refused");
            return Err(StepRefusal::Malformed);
        };
        if step.parents.len() > PARENTS_LIMIT {
            tracing::warn!("a step from another device has more parents than the limit and is refused");
            return Err(StepRefusal::Limit);
        }
        let delivered = match self.replica.receive(step, &AllowAll) {
            Ok(delivered) => delivered,
            Err(ReceiveError { delivered, .. }) => {
                // Neither the error nor the document is logged: the error names the document's file (§6).
                tracing::warn!("a step from another device could not be stored; the document closes");
                self.write_failed = true;
                delivered
            }
        };
        if delivered.is_empty() {
            return Ok(HostEvents::default());
        }
        let steps = self.sealed_as_stored(&delivered, sealed);
        Ok(HostEvents {
            windows: self.to_every_window(&WindowEvent::StepsDeliveredInterim { steps: delivered }),
            connections: self.to_connections(&steps, from),
        })
    }

    /// `steps` for every connection subscribed but `from`, in the order they attached. Steps a window makes are
    /// passed on through it too (Taiga #1044).
    #[must_use]
    pub fn to_connections(
        &self,
        steps: &[SealedStep],
        from: Option<ConnectionKey>,
    ) -> Vec<(ConnectionKey, ConnectionEvent)> {
        self.connections
            .attached
            .iter()
            .filter(|&(&key, attached)| attached.subscribed && Some(key) != from)
            .map(|(&key, _)| (key, ConnectionEvent::Steps(steps.to_vec())))
            .collect()
    }

    /// What goes to which connection for what this device made: each step, sealed as the store keeps it (D3160), to
    /// every connection subscribed, as it was stored before it was delivered (D3050). Its lock entries reach no
    /// connection until Taiga #1060 sends them. A step the store cannot give is said and left out, as when passing on.
    pub fn made_to_connections(&self, made: &[MadeHere]) -> Vec<(ConnectionKey, ConnectionEvent)> {
        let sealed: Vec<SealedStep> = made
            .iter()
            .filter_map(|item| match item {
                MadeHere::Step(step) => Some(step.id),
                MadeHere::Lock(_) => None,
            })
            .filter_map(|id| self.stored(id))
            .collect();
        if sealed.is_empty() {
            return Vec::new();
        }
        self.to_connections(&sealed, None)
    }

    /// The steps `delivered`, sealed as the store keeps them (D3160): `received` itself when it alone was delivered,
    /// else each read from the store, as steps that waited in the causal buffer came in other frames. One the store
    /// cannot give is said and left out: the other end catches it up when it next connects.
    fn sealed_as_stored(&self, delivered: &[Dot], received: &SealedStep) -> Vec<SealedStep> {
        if delivered == [received.id] {
            return vec![received.clone()];
        }
        delivered.iter().filter_map(|&id| self.stored(id)).collect()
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

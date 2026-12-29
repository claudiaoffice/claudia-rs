//! A place connection after its first frames (D3202, D3212): says who this device is, carries what `places` has to say, and
//! finds the documents both devices have, by their tags. A stranger's stays only for as long as an offer is open.

use std::collections::{BTreeSet, HashSet};
use std::net::SocketAddr;
use std::time::Duration;

use claudia_core::storage::Store;
use tokio::io::AsyncRead;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};

use super::caps::InHello;
use super::exchange::{HELLO_WITHIN, send};
use super::link::{Ended, Incoming};
use super::this_end::ThisEnd;
use super::wire::{
    ClosingReason, DeviceHello, DeviceId, DocumentNaming, DocumentTag, FRAME_LIMIT, HELLO_FRAME_LIMIT, Message,
    Received, encode,
};
use crate::places::{Met, PlaceLink, Reached, ToSay};
use crate::program::DocumentId;

/// How often this device's documents are looked at, beside each time one opens, comes or goes.
pub(super) const LOOK_EVERY: Duration = Duration::from_secs(2);

/// What a place connection begins with: the other's hello, and what the first frames settled.
pub(super) struct Opened {
    /// The device the other end proved to be.
    pub(super) device: DeviceId,
    /// Where it is.
    pub(super) address: SocketAddr,
    pub(super) hello: DeviceHello,
    pub(super) reached: Reached,
    pub(super) naming: DocumentNaming,
    /// The connection's room among those in their hello, which a stranger keeps until it offers something.
    pub(super) in_hello: Option<InHello>,
}

/// What this device says of itself.
pub(super) fn own_hello<S>(this: &ThisEnd<S>) -> Message {
    Message::DeviceHello(DeviceHello {
        name: this.places.this_device().name,
        port: this.port,
    })
}

/// Runs the place connection until it ends, and says how.
pub(super) async fn run<R, S>(
    incoming: Incoming<R>,
    queue: &mpsc::Sender<Vec<u8>>,
    this: &ThisEnd<S>,
    opened: Opened,
) -> Ended
where
    R: AsyncRead + Unpin,
    S: Store + Send + 'static,
    S::Error: Send + Sync + 'static,
{
    let Opened {
        device,
        address,
        hello,
        reached,
        naming,
        in_hello,
    } = opened;
    let was_dialled = matches!(reached, Reached::ItDialled);
    let met = this.places.met(Met {
        device,
        hello,
        address,
        reached,
    });
    // Also when it closes: the dialler has to learn who is here, to find the connection that counts.
    if was_dialled && let Err(ended) = send(queue, encode(&own_hello(this))).await {
        return ended;
    }
    let link = match met {
        Ok(link) => link,
        Err(reason) => return Ended::Closed(reason),
    };
    let connection = PlaceConnection {
        this,
        queue,
        naming,
        was_dialled,
        ours: this.documents.here(),
        theirs: HashSet::new(),
        tags_sent: false,
        link,
    };
    connection.run(incoming, in_hello).await
}

struct PlaceConnection<'a, S> {
    this: &'a ThisEnd<S>,
    queue: &'a mpsc::Sender<Vec<u8>>,
    naming: DocumentNaming,
    /// Whether the other end dialled this one.
    was_dialled: bool,
    /// This device's documents, as last looked at.
    ours: BTreeSet<DocumentId>,
    /// The other's tags, as last sent.
    theirs: HashSet<DocumentTag>,
    /// Whether this end sent its tags: from then on, each time they change.
    tags_sent: bool,
    link: PlaceLink,
}

impl<S> PlaceConnection<'_, S>
where
    S: Store + Send + 'static,
    S::Error: Send + Sync + 'static,
{
    async fn run<R: AsyncRead + Unpin>(mut self, mut incoming: Incoming<R>, mut in_hello: Option<InHello>) -> Ended {
        let mut opened = self.this.documents.starts();
        let mut came_or_went = self.this.documents.here_changes();
        let next_look = || Instant::now() + self.this.look_every;
        let mut look_at = next_look();
        // When a connection that nothing holds is closed.
        let mut idle_until = Instant::now() + HELLO_WITHIN;
        loop {
            // Many frames can come in one read: without this, whoever sends them keeps a thread of the program busy.
            tokio::task::consume_budget().await;
            let has_a_reason = self.link.has_a_reason();
            if has_a_reason {
                in_hello = None;
                idle_until = Instant::now() + HELLO_WITHIN;
            }
            let limit = self.frame_limit();
            let went = tokio::select! {
                // What ends the connection comes before what is read, which a stranger could keep coming.
                biased;
                to_say = self.link.next() => self.say(to_say).await,
                () = has_to_go(&mut in_hello) => Err(Ended::Closed(ClosingReason::Limit)),
                () = sleep_until(idle_until), if !has_a_reason => Err(Ended::Closed(ClosingReason::NoPlace)),
                received = incoming.next_within(limit) => received.and_then(|received| self.take(received)),
                () = either_changed(&mut opened, &mut came_or_went) => self.look_at_documents().await,
                () = sleep_until(look_at) => {
                    look_at = next_look();
                    self.look_at_documents().await
                }
            };
            if let Err(ended) = went {
                return ended;
            }
        }
    }

    /// The longest frame the other end may send: a stranger that dialled has no reason to send more than an offer has. One
    /// this device dialled may still know it, and then says at once which documents it has.
    fn frame_limit(&self) -> usize {
        if !self.was_dialled || self.this.places.is_place(self.link.device()) {
            FRAME_LIMIT
        } else {
            HELLO_FRAME_LIMIT
        }
    }

    async fn say(&mut self, to_say: ToSay) -> Result<(), Ended> {
        match to_say {
            ToSay::Message(message) => send(self.queue, encode(&message)).await,
            ToSay::Tags => {
                self.tags_sent = true;
                self.see_documents();
                self.send_tags().await
            }
            ToSay::Hello => send(self.queue, encode(&own_hello(self.this))).await,
            ToSay::AnotherCounts => Err(Ended::Closed(ClosingReason::Twice)),
            ToSay::LetGo => Err(Ended::Closed(ClosingReason::NoPlace)),
        }
    }

    fn take(&mut self, received: Received) -> Result<(), Ended> {
        let taken = match received {
            Received::Message(Message::Ping) => Ok(()),
            Received::Message(Message::Closing(reason)) => return Err(Ended::ClosedByOther(reason)),
            Received::Message(Message::Tags(tags)) => {
                self.theirs = tags.into_iter().collect();
                self.link.tags_came(self.common())
            }
            Received::Message(message) => self.link.came(message),
            Received::Unknown(kind) => {
                // Not above debug: a peer could fill the log with them.
                tracing::debug!(kind, "a frame of a kind this version does not know was passed over");
                Ok(())
            }
        };
        taken.map_err(Ended::Closed)
    }

    /// Looks at this device's documents: when they changed, the other is told.
    async fn look_at_documents(&mut self) -> Result<(), Ended> {
        if self.see_documents() && self.tags_sent {
            self.send_tags().await?;
        }
        Ok(())
    }

    /// Keeps which documents this device has now, and what both have, worked out anew when they changed: whether they did.
    fn see_documents(&mut self) -> bool {
        let ours = self.this.documents.here();
        let changed = ours != self.ours;
        if changed {
            self.ours = ours;
            self.link.own_documents_changed(self.common());
        }
        changed
    }

    async fn send_tags(&self) -> Result<(), Ended> {
        let mut tags: Vec<DocumentTag> = self.ours.iter().map(|&document| self.naming.ours(document)).collect();
        // Their order would tell which document came first.
        tags.sort_unstable();
        send(self.queue, encode(&Message::Tags(tags))).await
    }

    /// The documents here whose tag the other sent.
    fn common(&self) -> BTreeSet<DocumentId> {
        let both = |document: &&DocumentId| self.theirs.contains(&self.naming.theirs(**document));
        self.ours.iter().filter(both).copied().collect()
    }
}

/// Completes at the next change of either. Their senders are in the documents, which outlive the connection.
async fn either_changed<A, B>(one: &mut watch::Receiver<A>, other: &mut watch::Receiver<B>) {
    tokio::select! {
        _ = one.changed() => {}
        _ = other.changed() => {}
    }
}

/// Completes once the connection has to make room for another in its hello; never once it left it.
async fn has_to_go(in_hello: &mut Option<InHello>) {
    match in_hello {
        Some(in_hello) => in_hello.has_to_go().await,
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests;

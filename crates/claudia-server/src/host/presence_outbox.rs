//! What waits to go to one connection of presence and previews (D3162): only the latest per opening and per claim,
//! one not sent yet replaced by a newer one, so that presence never fills a channel and is sent before any step or
//! lock entry that waits. The document host puts into it without waiting; the connection takes out all of it at once.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use claudia_core::replication::{Dot, OpeningId};
use tokio::sync::Notify;

/// A presence or a preview, as it goes to another device: its key, its number and its body (D3162).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeerPlace {
    /// The presence of one opening.
    Presence {
        /// The opening.
        opening: OpeningId,
        /// A number that grows with each presence of the opening.
        number: u64,
        /// The body, its format byte first.
        body: Vec<u8>,
    },
    /// The preview of one claim.
    Preview {
        /// The claim's id.
        claim: Dot,
        /// A number that grows with each preview of the claim.
        number: u64,
        /// The body, its format byte first.
        body: Vec<u8>,
    },
}

impl PeerPlace {
    /// Its number.
    #[must_use]
    pub fn number(&self) -> u64 {
        match self {
            Self::Presence { number, .. } | Self::Preview { number, .. } => *number,
        }
    }
}

/// The key a [`PeerPlace`] is kept under: the latest of each key is all that is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum PlaceKey {
    Presence(OpeningId),
    Preview(Dot),
}

/// One connection's presence and previews that wait to be sent.
#[derive(Debug, Default)]
pub struct PresenceOutbox {
    waiting: Mutex<BTreeMap<PlaceKey, PeerPlace>>,
    put: Notify,
}

impl PresenceOutbox {
    /// Puts `place` in, in place of one of its key that waits with a smaller number; one that waits with a number as
    /// great is kept.
    pub fn put(&self, place: PeerPlace) {
        let key = match &place {
            PeerPlace::Presence { opening, .. } => PlaceKey::Presence(*opening),
            PeerPlace::Preview { claim, .. } => PlaceKey::Preview(*claim),
        };
        let mut waiting = self.waiting();
        if waiting.get(&key).is_some_and(|kept| kept.number() >= place.number()) {
            return;
        }
        waiting.insert(key, place);
        drop(waiting);
        self.put.notify_one();
    }

    /// Takes out everything that waits: presence first, then previews, each in its key's order.
    pub fn take(&self) -> Vec<PeerPlace> {
        std::mem::take(&mut *self.waiting()).into_values().collect()
    }

    /// Completes once something was put in since the last time it completed; at once if something was put in while
    /// nobody waited.
    pub async fn put_in(&self) {
        self.put.notified().await;
    }

    fn waiting(&self) -> MutexGuard<'_, BTreeMap<PlaceKey, PeerPlace>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn presence(opening: u64, number: u64) -> PeerPlace {
        PeerPlace::Presence {
            opening: OpeningId::from_random(opening.into()),
            number,
            body: vec![1],
        }
    }

    fn preview(counter: u64, number: u64) -> PeerPlace {
        PeerPlace::Preview {
            claim: Dot {
                opening: OpeningId::from_random(1),
                counter,
            },
            number,
            body: vec![1],
        }
    }

    #[test]
    fn only_the_latest_of_each_key_waits_and_presence_comes_out_first() {
        let outbox = PresenceOutbox::default();
        outbox.put(preview(1, 1));
        outbox.put(presence(5, 1));
        outbox.put(presence(5, 3));
        outbox.put(presence(5, 2));
        outbox.put(presence(6, 1));
        outbox.put(preview(1, 2));
        assert_eq!(outbox.take(), [presence(5, 3), presence(6, 1), preview(1, 2)]);
        assert_eq!(outbox.take(), []);
    }

    #[tokio::test]
    async fn putting_in_while_nobody_waits_is_noticed_by_the_next_wait() {
        let outbox = PresenceOutbox::default();
        outbox.put(presence(1, 1));
        tokio::time::timeout(std::time::Duration::from_secs(1), outbox.put_in())
            .await
            .unwrap();
        assert_eq!(outbox.take(), [presence(1, 1)]);
    }
}

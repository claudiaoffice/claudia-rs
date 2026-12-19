//! What a window asks of its document host beside its edits and its text (Taiga #1042): the version now, its
//! selection, and its events without waiting.

use claudia_core::replication::VersionVector;
use tokio::sync::oneshot;

use super::{AttachedWindow, WindowCharId, WindowEvent, WindowRequest};

impl AttachedWindow {
    /// What the replica has now; `None` when the document host has ended. Sent at once, the answer borrowing nothing.
    pub fn version_vector_now(&self) -> impl Future<Output = Option<VersionVector>> + Send + use<> {
        let (answer, answered) = oneshot::channel();
        let _ = self.requests.send(WindowRequest::VersionVectorNow { answer });
        async move { answered.await.ok() }
    }

    /// Tells the document host the window's selection, from one character to another, or none (protocol 4's
    /// `presence`). Nothing is answered; a document host that has ended is told nothing.
    pub fn select(&self, selection: Option<(WindowCharId, WindowCharId)>) {
        let _ = self.requests.send(WindowRequest::Presence {
            window: self.window,
            selection,
        });
    }

    /// The next event if one is waiting, without waiting for one: the events an answer came after are all waiting by
    /// the time the answer comes (D3005).
    pub fn event_now(&mut self) -> Option<WindowEvent> {
        self.events.try_recv().ok()
    }
}

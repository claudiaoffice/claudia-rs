//! What the device's presence reads of its lock sessions (D3107): the words the live session holds, and a
//! character a window named, as the sessions resolve it.

use claudia_core::replication::SessionChar;

use super::Sessions;
use crate::host::WindowId;
use crate::host::document_host::{HeldBy, HeldWords, WindowCharId};

impl Sessions {
    /// The words the live session holds, as the device's other windows are shown them (D3120); `None` when no session
    /// is live, or its window has gone.
    pub(in crate::host::document_host) fn held_words(&self) -> Option<HeldWords> {
        let window = self.typing_window?;
        let live = self.typing.live()?;
        let stretch = live.stretch_ids();
        Some(HeldWords {
            holder: HeldBy::OwnWindow {
                session: self.door.live_session(),
                window,
            },
            after: live.before_stretch(),
            stretch: stretch.first().copied().zip(stretch.last().copied()),
        })
    }

    /// The claim of the live session; `None` without one, or for one that claimed nothing, as on an offline branch
    /// (D3061).
    pub(in crate::host::document_host) fn live_claim(&self) -> Option<claudia_core::replication::Dot> {
        self.typing.live()?.claim()
    }

    /// `id`, named by `window`, as the sessions resolve it at the provisional id door: a dot, or a local number of the
    /// live session when it is `window`'s; `None` when it names nothing here (D3120).
    pub(in crate::host::document_host) fn resolve(&self, window: WindowId, id: WindowCharId) -> Option<SessionChar> {
        self.door.resolve(window, id, self.typing_window == Some(window))
    }
}

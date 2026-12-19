//! What a document host keeps of its windows beside their text (Taiga #1042): each window's selection, for the presence
//! others are shown (Taiga #1047, #1061), and the version now.

use claudia_core::replication::VersionVector;
use claudia_core::storage::Store;

use super::{DocumentHost, WindowCharId, WindowId};

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Keeps `selection` as `window`'s, or forgets it for `None`; a window not attached is passed over.
    pub fn select(&mut self, window: WindowId, selection: Option<(WindowCharId, WindowCharId)>) {
        match selection {
            Some(selection) if self.windows.contains(&window) => {
                self.selections.insert(window, selection);
            }
            _ => {
                self.selections.remove(&window);
            }
        }
    }

    /// `window`'s selection, as it last told it.
    #[must_use]
    pub fn selection(&self, window: WindowId) -> Option<(WindowCharId, WindowCharId)> {
        self.selections.get(&window).copied()
    }

    /// What the replica has now.
    #[must_use]
    pub fn version_vector(&self) -> &VersionVector {
        self.replica.history().version_vector()
    }
}

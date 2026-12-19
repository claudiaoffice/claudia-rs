//! What waits in the causal buffer and the lock stream's buffer, dropped by id (D3163, D3078).

use super::Replicated;
use crate::replication::Dot;

impl Replicated {
    /// Drops the steps named by `ids` that wait in the causal buffer, as
    /// [`History::drop_waiting`](crate::replication::History::drop_waiting) does. Waiting steps are in no view, so no
    /// view changes.
    pub(crate) fn drop_waiting(&mut self, ids: &[Dot]) -> usize {
        self.history.drop_waiting(ids)
    }

    /// Drops the lock entries named by `ids` that wait for what they follow. Waiting entries hold nothing back, so no
    /// view changes.
    pub(crate) fn drop_waiting_locks(&mut self, ids: &[Dot]) -> usize {
        self.locks.drop_waiting(ids)
    }
}

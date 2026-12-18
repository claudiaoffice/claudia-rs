//! Convergence of the whole replica (E18.1's acceptance): random edits of every kind on three to five replicas,
//! exchanged by gossip in any order with duplicates, end identical everywhere and when opened from the store.

mod harness;
mod named_ids;

use claudia_core::storage::MemoryStore;
use harness::{Stores, assert_converged, play, scenario};
use proptest::prelude::*;

/// Every replica keeps its steps in memory; opened again, it finds a copy of its store.
struct InMemory;

impl Stores for InMemory {
    type Store = MemoryStore;

    fn empty(&mut self, _replica: usize) -> MemoryStore {
        MemoryStore::default()
    }

    fn reopen(&mut self, _replica: usize, store: &MemoryStore) -> MemoryStore {
        store.clone()
    }
}

proptest! {
    /// Must not break: E18.1. The key risk of the kernel: replicas that diverge. Several replicas make edits of every
    /// kind at once (texts with paragraph breaks, row and column ids, register sets, moves in a list, parents), undo
    /// and redo them, some refused, claim and release parts, so that some steps are pending, and pass on what they
    /// have to each other in partial syncs, in any order and with duplicates; a newcomer catches up from one peer, and
    /// all prune their lock streams. Every replica ends with the same content, heads, version vector, applied steps,
    /// pending steps, lock entries and undo stacks, and so does each replica opened again from its store.
    #[test]
    fn must_not_break_replicas_that_exchange_their_steps_in_any_order_end_identical(
        scenario in scenario(0..60, false),
    ) {
        let mut played = play(&scenario, &mut InMemory);
        assert_converged(&mut played, &mut InMemory)?;
    }

    /// Replicas that remove rows while others write in them, on branches too, end identical: the same removals
    /// held out, on every branch (D3036).
    #[test]
    fn replicas_that_remove_rows_while_others_write_in_them_end_identical(scenario in scenario(0..40, true)) {
        let mut played = play(&scenario, &mut InMemory);
        assert_converged(&mut played, &mut InMemory)?;
    }
}

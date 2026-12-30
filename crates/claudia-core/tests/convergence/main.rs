//! Convergence of the whole replica (E18.1's acceptance): random edits of every kind on three to five replicas,
//! exchanged by gossip in any order with duplicates, end identical everywhere and when opened from the store.

mod harness;
mod named_ids;
#[path = "../sealed_toys/mod.rs"]
mod sealed_toys;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use claudia_core::replication::{OpeningId, Primitives, Replica, Rights, VersionVector};
use claudia_core::storage::{Keeper, MemoryStore, SealedOpening, Store};
use harness::{Sent, Stores, assert_converged, play, scenario};
use proptest::prelude::*;
use sealed_toys::{Toy, ToySeals};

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

/// As [`InMemory`], with a sealed document (D3274): each step and lock entry names the one before it of its opening, which signed it, and one
/// that comes too early waits.
struct Sealed;

fn records(store: &MemoryStore) -> BTreeMap<OpeningId, SealedOpening> {
    let Ok(records) = store.openings();
    records.into_iter().map(|record| (record.id, record)).collect()
}

#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a store that does not open is the failure wanted"
)]
impl Stores for Sealed {
    type Store = MemoryStore;

    fn empty(&mut self, _replica: usize) -> MemoryStore {
        MemoryStore::default()
    }

    fn reopen(&mut self, _replica: usize, store: &MemoryStore) -> MemoryStore {
        store.clone()
    }

    fn replica(opening: OpeningId, store: MemoryStore, judge: &impl Rights<Primitives>) -> Replica {
        let seals = ToySeals {
            opening,
            users: Mutex::default(),
            believes: true,
            fails: false,
            fails_locks: false.into(),
        };
        let (keeper, taken_back) = Keeper::open_checked(store, Arc::new(Toy)).expect("a replica's own store opens");
        assert_eq!(taken_back, [], "nobody changed it");
        Replica::unlock_sealed(opening, keeper, Some(Arc::new(seals)), judge).expect("a replica's own store opens")
    }

    fn steps(replica: &Replica) -> Vec<Sent> {
        let records = records(replica.store());
        let Ok(steps) = replica.store().missing_from(&VersionVector::default());
        let steps = steps.into_iter();
        steps
            .map(|step| Sent::SealedStep(records[&step.id.opening].clone(), step))
            .collect()
    }

    fn locks(replica: &Replica) -> Vec<Sent> {
        let records = records(replica.store());
        let Ok(entries) = replica.store().locks();
        let entries = entries.into_iter();
        entries
            .map(|entry| Sent::SealedLock(records[&entry.id.opening].clone(), entry))
            .collect()
    }
}

proptest! {
    /// Must not break: E18.9. The key risk of checking what comes before it is read: replicas of a sealed document that diverge, or lack for
    /// good what came in another order than it was made.
    #[test]
    fn must_not_break_replicas_of_a_sealed_document_end_identical(scenario in scenario(0..60, false)) {
        let mut played = play(&scenario, &mut Sealed);
        assert_converged(&mut played, &mut Sealed)?;
    }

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

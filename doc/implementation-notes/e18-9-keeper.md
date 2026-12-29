# Kept and delivered apart (E18.9, step 2A, first half)

The decisions are D3265 and D3266, the design `doc/notes/e18-9-keeper.md`. This half separates the two while a replica is always
there. The second takes the replica out of a locked document.

## Where it is

| What | Where |
| --- | --- |
| `Keeper`, `StepEnvelope`: what is kept, and what waits in memory for the one before it in its opening | `claudia-core/src/storage/keeper.rs` |
| `Undelivered`: what waits to be delivered, each under one thing it lacks | `claudia-core/src/replication/undelivered.rs` |
| Taking in a step or lock entry as it came | `Replica::receive_as_it_came`, `receive_lock_as_it_came` |
| Passing on what is kept, showing what is delivered | `host/document_host/connections.rs`, `lock_sync.rs` |
| When everybody is asked anew | `host/document_host/asking.rs` |
| Meetings still to be judged | `host/document_host/unjudged.rs`, `program/met.rs` |

## Worth knowing

- **`StepEnvelope::read` is the only way the keeper learns of a step.** Today it unseals the step. In step 4 it reads what stands in the
  clear, and checks the opening's signature there.
- **One mechanism for opening and receiving.** `History::replay` and `Locks::replay` feed what they read to the code that takes in a step
  live. Lock entries that the floor counts are the exception: they had all been delivered when the store was pruned.
- **A kept step's content is read again from the store** when its turn comes. Only what just came is at hand.
- **After a failed write** the step waits in the keeper. It is tried again with the next step of its opening, though the document host
  closes the document before that (D3093).

## Checked

- Property (`claudia-core/tests/kept_and_delivered.rs`): three devices' steps, claims and releases arrive in any order, with restarts in
  between. After each arrival, a replica opened from the store has the same order, text, lock entries and waiting steps as the live one.
- 10,000 steps, before and after: taken in within about 0.06 s, opened within about 0.06 s (`cargo run --release -p claudia-core --example
  taking_in`).

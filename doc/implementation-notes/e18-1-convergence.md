# E18.1 · Convergence property tests

Task #1016, the acceptance test of the kernel's story, on top of #1009, #1010, #1011 and #1015
(`e18-1-ids-and-steps.md`, `e18-1-text-sequence.md`, `e18-1-registers.md`, `e18-1-storage.md`). It adds tests only;
no source file of a crate changed.

| Item                                   | What it is                                                                        |
| -------------------------------------- | --------------------------------------------------------------------------------- |
| `claudia-core/tests/convergence/`      | The one convergence harness over the whole replica, and the story's marked test    |
| `claudia-core/tests/cost.rs`           | Cost guards that count work: store calls and rights checks per make, receive, open |
| `claudia-document-file/tests/plain_file_store.rs` | The harness again, smaller, with every replica in a folder of its own   |
| `tests/text.rs`, `tests/registers_and_id_sequences.rs` | Small tests of P2P design decisions 6, 11 and 18; D3033's words never interleave   |

## The harness

`harness.rs` plays a `Scenario` and checks it; `lowering.rs` turns random edits into merge primitives on the replica
that makes them, as the domain will.

- **Peers.** Three to five replicas, each opened from an empty store of a `Stores` implementation (memory, or a folder).
- **Edits.** A step holds one or two edits of any kind, so that one step can change several sequences and registers: typing and
  deleting in the document's body or in a box's words, paragraph breaks included; inserting and deleting row and
  column ids; setting registers to every kind of value, or clearing them; moving one or two things in a list; giving a
  thing a parent; writing in a row (a register keyed by its id). Five things only, so that edits made at once often
  meet on one thing.
- **Branches** (#1013). A peer may restore the checkpoint after one of its steps, switch to main or a branch it knows
  (those started by a step, and the removals held out of main), or merge one into the branch it is on; its edits
  are lowered on the branch it is on. A second property, `replicas_that_remove_rows_while_others_write_in_them_end_identical`,
  has only row edits, so that removals often cross work (main has a crossed removal in about one case in ten; with edits of every kind, one in forty).
- **Refused steps.** About one step in seven is made by a reader, whom the rights check refuses on every replica,
  also where the step is made (D3042).
- **Gossip** (P2P design, decision 7). A sync passes part of what one peer has (one to four quarters of its steps) to
  another, in a random order with about a third of the steps twice. Steps whose parents did not come wait in the
  causal buffer. At the end everyone meets everyone, in a random order of pairs; then a newcomer catches up from one
  peer alone.
- **Checks** (`assert_converged`). The first replica has every step made, and applies exactly the writer's: the
  others are refused (D3042). Without this check a kernel that ignored the rights check, or lost a step everywhere,
  still passed, since its replicas agreed. Every replica, the newcomer included, has nothing waiting and the same
  content (texts, id lists, registers with their losers), version vector, heads, steps and applied steps. Each replica opened
  again from its store has the same content, the same steps in the same order, heads, version vector and applied
  steps. Following parents never loops, and the list is strictly ordered by (place key, dot). Every replica, and each
  opened again, knows the same branches, each with the same content, heads and crossed removals: the branches peers
  worked on were kept up step by step, the others, and all of an opened replica's, are made from the history at once.
- **The marked test** is `must_not_break_replicas_that_exchange_their_steps_in_any_order_end_identical`, 256 cases of
  up to 60 events: about 0.9 s in a debug build. The plain-file run has 16 cases of up to 20 events (0.05 s on
  tmpfs; every step costs two flushes on a disk).
- **Regressions.** No case failed while the harness was written, so no new regression file was made; the one of
  `causal_delivery.rs` stays.

### What it replaced

The harness checks everything the per-task "ends the same" properties checked, on all sequences and registers at once,
with partial syncs, more peers, a newcomer and reopening. Removed: `text_convergence.rs` (its words-never-interleave
property moved to `text.rs`), `container_convergence.rs` (its parent and list properties are now checks of every harness
run), the two convergence properties of `causal_delivery.rs` (its stamp, heads and replay properties stay, on the cheap
toy payload) and the reopening property of `storage.rs`.

## Cost guards

core.md, "Cost": execute does not slow as the history grows, opening is linear, lookups are constant. The guards in
`tests/cost.rs` count, at a history of 10 and of 100 steps, what a replica asks of a counting store and a counting
rights check:

| Path                     | Counted                                                               |
| ------------------------ | --------------------------------------------------------------------- |
| Making a step            | 1 append, 0 reads, 1 rights check                                    |
| Receiving a ready step   | 1 append, 0 reads, 1 rights check; a duplicate: nothing; nothing waits |
| Opening                  | 3 reads of the store (steps, lock floor, lock entries), each step read once and checked once |

The text's lookups are guarded since #1010: `check()` asserts after every edit of the sequence's property tests that
the tree's depth is at most 2 + log₈(step chunks), and a lookup is one step per level.

Not counted, and why: the work in memory of the history, the sequences and the registers (the causal buffer is searched
again after each delivery, quadratic in the steps waiting, see `e18-1-ids-and-steps.md`; `Registers::ordered` scans the
registers of one property). Counting it needs counters inside the kernel, code that exists only for tests; a counting
allocator is deterministic but counts `Vec` growth, too noisy for a guard. A benchmark with counters comes when a
measurement asks for it (coding standards §14).

## P2P design decisions 4–27 and their tests

The acceptance of E18.1 asks that decisions 4–27 of `doc/transition/1-claudia-local-first-p2p-redesign.md` each have
a test. Those the kernel can cover now have one; the others name what brings them.

| # | Decision (short) | Test(s), or what brings it |
| --- | --- | --- |
| 4 | Steps made where typed, author gives id and time, signs | `history.rs`: `the_counters_of_a_device_go_on_without_gaps_one_per_dot`, `a_new_step_names_the_heads_its_author_had_seen_as_parents` (time); signing: M9 |
| 5 | Ids are device + counter; step chunks | `history.rs`: counters; `sequence/tests.rs`: `the_characters_of_one_insert_are_one_step_chunk`; the harness (ids unique across five devices) |
| 6 | Order from parents and Lamport; UTC for people | `history.rs`: `steps_are_ordered_by_lamport_timestamp_then_device`; `causal_delivery.rs`: `a_step_is_stamped_after_each_of_its_parents`; `registers_and_id_sequences.rs`: `the_time_for_people_decides_no_set` (new: of two sets made at once, the one with the far later clock loses to the later Lamport timestamp) |
| 7 | Anyone passes steps on | The harness: partial gossip syncs and a newcomer from one peer; `must_not_break_…` |
| 8 | Names, not positions: character ids, row and column ids, position keys | `text.rs`: `a_received_step_is_applied_and_its_characters_keep_their_dots`; `registers_and_id_sequences.rs`: `rows_take_the_steps_dots_and_are_deleted_like_characters`; `position_key.rs` tests; the harness. "B7" as display: M7 |
| 9 | Paragraphs start with a break | `text.rs`: `enter_inserts_a_paragraph_break_…`, `joining_paragraphs_deletes_a_break_…`, `a_paragraph_split_by_one_device_while_another_types_in_it_keeps_both`; paragraph breaks in the harness |
| 10 | Runs in a B+ tree counting characters | `sequence/tests.rs`: `the_tree_agrees_with_a_plain_list` with the depth guard |
| 11 | One register per property | `registers_and_id_sequences.rs`: `different_properties_of_one_thing_set_at_once_both_stand` (new) |
| 12 | Lossless merges by themselves, else a branch | By themselves: the harness, `of_two_sets_made_at_once_the_later_wins_and_the_other_is_told` (losers kept); the branch: `crossed_removals.rs` (#1013); two moves of one thing at once and loops of parents stay merged by the later set (D3049), their branch is M4–M5's |
| 13 | Offline work arrives as a branch | `branches.rs`: `offline_work_on_a_branch_is_merged_by_one_step_when_others_went_on` (D3027's stand-in: merged by itself); offline work on main merging by itself: the harness's partial syncs. The offer: M9 |
| 14 | A removal crossing an edit goes to a branch | `crossed_removals.rs`: `a_row_removed_while_someone_writes_in_it_stays_and_the_removal_goes_to_a_branch`, `a_removal_crossing_a_new_use_goes_to_a_branch`, `joining_paragraphs_while_someone_sets_one_is_no_crossing` (D3034), `a_removal_is_merged_by_repeating_it_after_the_work`; the harness: `replicas_that_remove_rows_while_others_write_in_them_end_identical`. Removals of objects, entries, names: M3+ |
| 15 | Same name at once: a suffix | M3+ (the domain's names) |
| 16 | A sort is a setting | M7 (the grid's sort, a register the domain reads) |
| 17 | Marks from character id to id, Peritext | M3+ (composes: proposals, languages) |
| 18 | Words in boxes and notes by character operations | `text.rs`: `two_people_typing_in_one_box_at_once_keep_both_words` (new); a box's words in the harness |
| 19 | Derived values are not steps | M3+ (no derived values exist in the kernel) |
| 20 | Restoring a checkpoint starts a branch | `branches.rs`: `restoring_a_checkpoint_shows_what_it_had_seen_and_makes_no_step`, `the_first_step_on_a_restored_checkpoint_starts_a_branch_named_by_it`, `switching_back_and_forth_loses_nothing_and_changes_no_id`; restores, switches and merges in the harness |
| 21 | Merging a branch back waits for locks | The merge: `branches.rs`: `a_merge_is_one_step_after_the_heads_of_both_and_the_branch_left_stays`; waiting (#1014): `locks/refusal.rs`: `a_merge_waits_only_for_locks_on_its_target`, `locks/pending.rs`: `a_merge_that_touches_a_held_part_is_pending_as_a_whole` |
| 22 | Locks stay and forbid editing | `locks/refusal.rs`: `my_own_program_refuses_a_held_part`, `the_owner_of_a_lock_may_edit_it`, `one_held_part_blocks_a_whole_batch`, `an_expired_lock_stops_blocking`, `presence_alone_never_blocks`, `an_undo_is_held_while_someone_else_holds_the_part`; the harness refuses held edits |
| 23 | What can be held | By ids (#1014): characters, ids of rows, things and what names them (`locks/refusal.rs`, the harness's claims of things, characters and rows); `a_session_holds_the_deleted_characters_inside_its_stretch`; the domain's parts (blocks, slides, styles): M3+ |
| 24 | Two claims at once: the smaller (Lamport, device) wins | `locks/main.rs`: `of_two_claims_at_once_the_smaller_stamp_wins_on_every_replica`, `a_claim_made_after_the_others_release_holds`, `a_lock_handed_over_to_a_new_session_before_the_old_release_keeps_holding`; `locks/pending.rs`: `a_claim_that_lost_makes_nothing_pending` |
| 25 | Every replica checks locks; pending steps | `locks/pending.rs`: `a_crossing_step_is_pending_on_every_replica_until_the_release`, `a_pending_set_counts_as_made_after_the_release_and_wins_over_the_claimants`, `a_newcomer_and_a_replica_opened_again_decide_alike`; `locks/pruning.rs` (D3032); the harness: pending steps and lock entries identical everywhere, also opened again and after pruning |
| 26 | Lock sessions | `locks/sessions.rs`: `typing_and_deleting_in_a_session_leaves_only_the_result`, `removing_old_characters_leaves_one_delete_and_the_edge_stays`, `a_session_left_by_a_crash_is_recovered_onto_its_branch`, undo in a session (Taiga #1012); `storage.rs`: `a_session_ended_again_after_its_store_failed_leaves_its_result_once` |
| 27 | Redaction | M9 |

Undo (#1012) is named by none of decisions 4–27; its tests came with it (D3031, D3059, `e18-1-undo.md`), and the
harness undoes and redoes too.

## Design questions

Asked of a second opinion (Fable), which agreed with each choice; none shapes an interface, so none is a decision.

| Question | Fable | Choice |
| --- | --- | --- |
| How the plain-file store runs the harness, since `claudia-core` cannot depend on `claudia-document-file` | Include the harness by `#[path]`; public interface only; `proptest!` blocks per crate | As Fable said; `proptest` becomes a dev-dependency of `claudia-document-file` (D3040 already allows it for the kernel's property tests) |
| Which per-task tests to fold | Fold, keeping the cheap toy-payload properties and the dense focused ones | As above; mutants on the replication files after folding, below |
| How to guard cost without time | Counting store and rights, at n and 10 n; duplicates cost nothing; nothing waits | As Fable said; in-memory work not counted, see above |

## Assumptions

- The harness is included in a second crate by its path; both test binaries use every item of it, so no `dead_code`
  expectation is needed. A change to it must keep that true.
- A replica's device in the harness is derived from its number; the newcomer's number is the number of peers.
- The plain-file run's folders are under the system's temporary folder, one per replica, made again for each case.

## Left for later tasks

- Locks came with #1014 (`e18-1-locks.md`): claims and releases among the events, lock entries in the syncs, pruning
  at the end, pending steps and lock entries in the checks. Branches came with #1013, undo and redo with #1012.
- Peers that send what a version vector misses (`Store::missing_from`) instead of their whole history: M2's sync.
- Dishonest peers (anchors, deletes, `replaces` outside a step's causal past) are not generated: an honest lowering
  only names what its replica has. M9.

## Mutants

No source file changed, so no file of the task's own has mutants. To check that folding the per-task convergence
tests lost nothing, `cargo mutants` ran on the replication files they covered (`history.rs`, `content.rs`,
`registers.rs`, `register.rs`, `replica.rs`, `primitive.rs`) with the folded suite: 128 mutants, 77 caught, 51
unviable, none missed.

In review, the harness alone was run against hand-made faults: inserts at one place not ordered by key (RGA's skip
removed), and a register that drops a set arriving after a later one, each fail the marked test on its first case. A
kernel that ignored the rights check passed it until the check of applied steps above was added. A tie-break that
is wrong but the same everywhere (the smaller stamp wins) converges, so no convergence test can catch it; the unit
tests of `register.rs` and `registers_and_id_sequences.rs` do.

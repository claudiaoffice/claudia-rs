# E18.1 · Convergence property tests

Task #1016, the acceptance test of the kernel's story, on top of #1009, #1010, #1011 and #1015
(`e18-1-ids-and-steps.md`, `e18-1-text-sequence.md`, `e18-1-registers.md`, `e18-1-storage.md`). It adds tests only;
no source file of a crate changed.

| Item                                   | What it is                                                                        |
| -------------------------------------- | --------------------------------------------------------------------------------- |
| `claudia-core/tests/convergence/`      | The one convergence harness over the whole replica, and the story's marked test    |
| `claudia-core/tests/cost.rs`           | Cost guards that count work: store calls and rights checks per make, receive, open |
| `claudia-document-file/tests/plain_file_store.rs` | The harness again, smaller, with every replica in a folder of its own   |
| `tests/text.rs`, `tests/containers.rs` | Small tests of P2P design decisions 6, 11 and 18; D3033's words never interleave   |

## The harness

`harness.rs` plays a `Scenario` and checks it; `lowering.rs` turns random edits into merge primitives on the replica
that makes them, as the domain will.

- **Peers.** Three to five replicas, each opened from an empty store of a `Stores` implementation (memory, or a folder).
- **Edits.** A step holds one or two edits of any kind, so that one step can change several containers: typing and
  deleting in the document's body or in a box's words, paragraph markers included; inserting and deleting row and
  column ids; setting registers to every kind of value, or clearing them; moving one or two things in a list; giving a
  thing a parent. Five things only, so that edits made at once often meet on one thing.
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
  steps. Following parents never loops, and the list is strictly ordered by (place key, dot).
- **The marked test** is `must_not_break_replicas_that_exchange_their_steps_in_any_order_end_identical`, 256 cases of
  up to 60 events: about 0.9 s in a debug build. The plain-file run has 16 cases of up to 20 events (0.05 s on
  tmpfs; every step costs two flushes on a disk).
- **Regressions.** No case failed while the harness was written, so no new regression file was made; the one of
  `causal_delivery.rs` stays.

### What it replaced

The harness checks everything the per-task "ends the same" properties checked, on all containers at once, with
partial syncs, more peers, a newcomer and reopening. Removed: `text_convergence.rs` (its words-never-interleave
property moved to `text.rs`), `container_convergence.rs` (its parent and list properties are now checks of every
harness run), the two convergence properties of `causal_delivery.rs` (its stamp, heads and replay properties stay,
on the cheap toy payload) and the reopening property of `storage.rs`.

## Cost guards

core.md, "Cost": execute does not slow as the history grows, opening is linear, lookups are constant. The guards in
`tests/cost.rs` count, at a history of 10 and of 100 steps, what a replica asks of a counting store and a counting
rights check:

| Path                     | Counted                                                               |
| ------------------------ | --------------------------------------------------------------------- |
| Making a step            | 1 append, 0 reads, 1 rights check                                    |
| Receiving a ready step   | 1 append, 0 reads, 1 rights check; a duplicate: nothing; nothing waits |
| Opening                  | 1 read of the store, each step read once and checked once             |

The text's lookups are guarded since #1010: `check()` asserts after every edit of the sequence's property tests that
the tree's depth is at most 2 + log₈(runs), and a lookup is one step per level.

Not counted, and why: the work in memory of the history and the containers (the causal buffer is searched again after
each delivery, quadratic in the steps waiting, see `e18-1-ids-and-steps.md`; `Registers::ordered` scans the registers
of one property). Counting it needs counters inside the kernel, code that exists only for tests; a counting allocator
is deterministic but counts `Vec` growth, too noisy for a guard. A benchmark with counters comes when a measurement
asks for it (coding standards §14).

## P2P design decisions 4–27 and their tests

The acceptance of E18.1 asks that decisions 4–27 of `doc/transition/1-claudia-local-first-p2p-redesign.md` each have
a test. Those the kernel can cover now have one; the others name what brings them.

| # | Decision (short) | Test(s), or what brings it |
| --- | --- | --- |
| 4 | Steps made where typed, author gives id and time, signs | `history.rs`: `the_counters_of_a_device_go_on_without_gaps_one_per_dot`, `a_new_step_names_the_heads_its_author_had_seen_as_parents` (time); signing: M9 |
| 5 | Ids are device + counter; runs | `history.rs`: counters; `sequence/tests.rs`: `the_characters_of_one_insert_are_one_run`; the harness (ids unique across five devices) |
| 6 | Order from parents and Lamport; UTC for people | `history.rs`: `steps_are_ordered_by_lamport_timestamp_then_device`; `causal_delivery.rs`: `a_step_is_stamped_after_each_of_its_parents`; `containers.rs`: `the_time_for_people_decides_no_set` (new: of two sets made at once, the one with the far later clock loses to the later Lamport timestamp) |
| 7 | Anyone passes steps on | The harness: partial gossip syncs and a newcomer from one peer; `must_not_break_…` |
| 8 | Names, not positions: character ids, row and column ids, position keys | `text.rs`: `a_received_step_is_applied_and_its_characters_keep_their_dots`; `containers.rs`: `rows_take_the_steps_dots_and_are_deleted_like_characters`; `position_key.rs` tests; the harness. "B7" as display: M7 |
| 9 | Paragraphs are markers | `text.rs`: `enter_inserts_a_paragraph_marker_…`, `joining_paragraphs_deletes_a_marker_…`, `a_paragraph_split_by_one_device_while_another_types_in_it_keeps_both`; markers in the harness |
| 10 | Runs in a B+ tree counting characters | `sequence/tests.rs`: `the_tree_agrees_with_a_plain_list` with the depth guard |
| 11 | One register per property | `containers.rs`: `different_properties_of_one_thing_set_at_once_both_stand` (new) |
| 12 | Lossless merges by themselves, else a branch | By themselves: the harness, `of_two_sets_made_at_once_the_later_wins_and_the_other_is_told` (losers kept); the branch: #1013 |
| 13 | Offline work arrives as a branch | #1013 |
| 14 | A removal crossing an edit goes to a branch | Kernel part: `sequence/tests.rs`: `a_deleted_character_still_anchors_inserts`; the branch: #1013 |
| 15 | Same name at once: a suffix | M3+ (the domain's names) |
| 16 | A sort is a setting | M7 (the grid's sort, a register the domain reads) |
| 17 | Marks from character id to id, Peritext | M3+ (composes: proposals, languages) |
| 18 | Words in boxes and notes by character operations | `text.rs`: `two_people_typing_in_one_box_at_once_keep_both_words` (new); a box's words in the harness |
| 19 | Derived values are not steps | M3+ (no derived values exist in the kernel) |
| 20 | Restoring a checkpoint starts a branch | #1013 |
| 21 | Merging a branch back waits for locks | #1013 with #1014 |
| 22 | Locks stay and forbid editing | #1014 |
| 23 | What can be held | #1014 (footprints), M3+ for the domain's parts |
| 24 | Two claims at once: the smaller (Lamport, device) wins | #1014 |
| 25 | Every replica checks locks; pending steps | #1014; the rights hook it builds on is the same on every replica: the harness's refused steps, `history.rs`: `a_refused_step_is_kept_and_passed_on_but_never_applied` |
| 26 | Lock sessions | #1014 |
| 27 | Redaction | M9 |

Undo (#1012) is named by none of decisions 4–27; its tests come with it (D3031).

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

- Branches (#1013), undo (#1012) and locks (#1014) add their primitives and pending steps to the harness's edits and
  checks: a branch's steps, an undo's, a pending step hidden until its release, all identical on every replica.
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
tests of `register.rs` and `containers.rs` do.

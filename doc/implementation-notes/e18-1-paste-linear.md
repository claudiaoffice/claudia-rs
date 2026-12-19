# E18.1 · Typing a large paste into a lock session in linear time

Task #1140, on top of the lock sessions of #1044 (`e18-2-lock-sessions.md`, D3028, D3120, D3126). #1042 found and
#1053 measured that a 32,767-character `replace_text` (protocol 4's `limits.max_text`) took about 9.6 s in a debug
build. Two costs grew with the square of a paste's length:

- `Session::type_text` looked up the cursor's slot once per character with `slot_index`, which scans every slot;
- every undo unit kept a copy of the locked text, and a space begins a unit, so a paste of words kept one copy per
  word, and `save_session`, which composes calls after every command, wrote them all.

| Item | What it is |
| --- | --- |
| `Session::type_text` | Looks up the cursor's slot once, and puts the characters of each undo unit in at once |
| `SlotSplice`, `SessionUnit`, `LockedText` (`session/locked_text.rs`) | An undo or redo unit as the slot splices that take the locked text back (D3079) |
| `LockedText::apply`, `take_back` | Makes a splice and returns the one that takes it back; makes a unit's splices last to first |
| `Session::splice` | Each keystroke's splice of the locked text, recorded in the unit of its keystroke |
| `locked_text::kept_only` | Rebuilds the units when kept characters are left out (Taiga #1115) |
| `Session::begins_unit`, `took` | The two halves of `keystroke`, so that `type_text` puts a unit's characters in before the next unit begins |
| `Slot::deleted`, `Slot::kept_by` | What is left of a slot once deleted; whether `keep_only` keeps it |
| `SESSION_FORMAT` 3 | The saved session holds the units as slot splices; format 2 is refused as older |

## How it works

- **One lookup per paste** (`session.rs`). `slot_index(cursor)` is the index of the visible slot right after the
  cursor, or the end; tombstones before it stay before the new characters. After a new character goes in at index i,
  the cursor's slot is at i + 1, so the index is kept as the characters go in.
- **A unit's characters go in at once.** The characters typed are gathered and put in as one splice when an undo unit
  begins (after a word, a change of kind or a pause, as `keystroke` decides) and at the end.
- **Units are slot splices** (`session/locked_text.rs`, D3079). A slot splice names a run of slots `at..at + len`, the
  slots that take its place and the cursor. Making it returns the splice that takes it back. A keystroke that begins a
  unit pushes an empty unit; `type_text`, `backspace`, `delete_forward` and `delete_range` each make one splice, through
  `Session::splice`, which pushes what takes it back onto the unit. Undo makes the unit's splices last to first and
  pushes what takes those back onto redo; redo is the same the other way. Moving the cursor makes no splice, as it made
  no copy before: an undo brings back the cursor of the unit's first splice, the one it had when the unit began.
- **Deleting a range is one splice**, not one removal per new character, which moved the tail each time.
- **Leaving kept characters out** (`keep_only`, Taiga #1115). Every state an undo or redo brings back holds the same
  kept characters, removed or not, since no keystroke adds or takes away one. So `keep_only` first asks whether `here`
  refuses any kept character of the locked text; if not, which is every ending but the rare one with a hidden
  character, nothing changes. Otherwise each stack is rebuilt: the states are brought back one after the other on a
  scratch copy, each is filtered with `LockedText::keep_only` as before, and the unit becomes the one splice between
  two filtered states (their common start and end left out). A unit left with nothing to splice keeps its cursor and
  stays, so Ctrl-Z ends the session no earlier than before.
- **The saved session** (`storage/sealed.rs`): `SESSION_FORMAT` is 3. A session of format 2 is refused on recovery as
  `UnsealError::OlderFormat` and stays in the store, as one of format 1 is. Nothing calls `Replica::recover` yet, so
  opening a document is not blocked by one; but beginning a new session saves over it (for #1045).

## Timings and sizes (debug build, this laptop, a scratch probe; 32,767 characters into a session of 4)

| What | Before | After |
| --- | --- | --- |
| Paste without spaces | 8.9 s | 3.6 ms |
| Paste of words (`"word "` × 6,553) | 1.7–3.9 s (two runs) | 6.9 ms |
| Slots the session holds after the paste of words | 107,423,337 (2.58 GB) | 32,769 (about 1.3 MB with its 6,554 splices) |
| Saved session after the paste of words (`postcard`) | 563,255,602 bytes | 232,524 bytes |
| Encoding it for `save_session` | 21.9 s | 7.8 ms |
| Cloning the session (composes does so per command) | 2.5 s | 2.0 ms |
| Undoing all 6,554 units, then redoing them | (a swap each) | 2.6 ms, 2.7 ms |
| Paste again at the start of the stretch; delete both pastes in one range | (not measured) | 4.0 ms; 6.4 ms |
| `keep_only` refusing one kept character after the paste of words | (not measured; a filter of every copy) | 5.8 s |
| Slots the lookups visit for the paste without spaces (the cost guard) | 536,920,062 | 3 |

"Before" is `origin/main` for the first line and the cost guard, and commit `b0510cf2` (the lookup fixed, the copies
kept) for the paste of words.

## Second opinion (Fable)

For the lookup, Fable compared keeping the index within `type_text` (A), an index kept on the session such as a Fenwick
tree over visibility or a map from local number to slot (B), and a rope or persistent vector (C), and picked A: B and C
add state that every undo, redo and `keep_only` must keep up to date, for a cost that arises within one call; A is local
and the cheapest to reverse. Fable confirmed the index rule, tombstones and a cursor at the end included, and named the
traps: the unit rule must be `keystroke`'s own (a pause of 0 makes every character a unit), an empty paste must leave
redo and the last keystroke alone. Fable found the quadratic `delete_range`, and that A alone left the copies.

For the copies, Fable recommended units of reversible splices, and rebuilding them for `keep_only` by bringing back each
state rather than shifting indices, with the risk that a unit left with nothing to splice must stay. Not taken: merging
adjacent splices of a unit (each keystroke stays one splice; a paste of a word is one already), to keep the code small.

## Decisions

- D3079 (undecided): undo and redo units as slot splices; saved session format 3; format 2 refused, not migrated. The
  coordinator chose "drop format 2" on 2026-12-19; the owner confirms. It would supersede D3126 in part.

## Assumptions

- A paste reaches the kernel as one `type_text` call: composes' `type_into` passes the whole text of a `replace_text`.
- No saved session of format 2 exists outside development builds (pre-release).

## Tests

- `a_paste_visits_each_slot_a_few_times_not_once_per_character` (`session/tests.rs`): a cost guard that counts work,
  not time (core.md, "Cost"). Before the fix it counted 536,920,062 slots and took 23 s.
- `a_paste_of_words_undoes_and_redoes_a_word_at_a_time` (`session/tests.rs`).
- `must_not_break_undo_kept_as_splices_brings_back_what_a_copy_did` (`session/model_tests.rs`, proptest): a model that
  keeps a copy per unit, as sessions did, run beside a session over random typing (spaces and pauses included),
  Backspace, Delete, range deletes, cursor moves, undo, redo and `keep_only`; after each, the locked texts and the stack
  sizes agree, and at the end every state on either stack comes back. 20,000 cases passed once; two planted bugs (units
  rebuilt in the wrong order, a splice's cursor lost) failed at once.
- `a_unit_left_with_nothing_to_splice_still_brings_back_its_cursor` (`session/model_tests.rs`).
- `a_new_unit_leaves_the_units_before_it_as_they_were` (`session/tests.rs`): no empty splice goes into the unit
  before, which the saved session would hold.

## Mutation testing

`cargo mutants --in-diff` against `origin/main`, as CI runs it: 76 mutants, 71 caught, 4 unviable, 1 missed. The one
missed, `count > 0` to `>= 0` in `Session::put`, recorded an empty splice into the unit before: undo brings back the
same, but the saved session differs. `a_new_unit_leaves_the_units_before_it_as_they_were` now catches it.
- `a_saved_session_of_an_older_format_is_named_as_older_and_kept` (`tests/recovery.rs`) now covers formats 1 and 2.
- The existing session tests of the kernel and composes pass unchanged.

## Bugs found

- Size 2: undo copies made a paste of words cost memory and saved bytes with the square of its length (fixed here).
- Size 2: `delete_range` was quadratic in the number of new characters deleted (fixed here).

## What could not be run

- The timings come from a debug build on one laptop; CI does not time them, by design: the guard counts work.
- Not run through the document host and a window (`claudia-server` is being refactored by #1144); composes' tests pass.

## Not done here

- `keep_only` with a character left out still costs the number of units times the length (5.8 s after a 32k paste of
  words, debug), as the copies did. It runs only when a session's branch lost a character to someone's claim (#1115).
  A Taiga task is drafted for it.

# E18.1 · Typing a large paste into a lock session in linear time

Task #1140, on top of the lock sessions of #1044 (`e18-2-lock-sessions.md`, D3028, D3120, D3126). #1042 found and
#1053 measured that a 32,767-character `replace_text` (protocol 4's `limits.max_text`) took about 9.6 s in a debug
build. Costs that grew with the square of a paste's length:

- `Session::type_text` looked up the cursor's slot once per character with `slot_index`, which scans every slot, and
  moved the text after the cursor once per character;
- every undo unit kept a copy of the locked text, and a space begins a unit, so a paste of words kept one copy per
  word, and `save_session`, which composes calls after every command, wrote them all;
- `delete_range` removed new characters one at a time, moving the tail each time.

| Item | What it is |
| --- | --- |
| `Session::type_text` | Looks up the cursor's slot once, puts the whole paste in at once, and gives each session unit it begins the splice that takes its characters back |
| `SlotSplice`, `SessionUnit`, `LockedText` (`session/locked_text.rs`) | A session unit as the slot splices that take the locked text back (D3079; vocabulary) |
| `LockedText::apply`, `take_back` | Makes a splice and returns the one that takes it back; makes a unit's splices last to first |
| `Session::splice`, `took_back` | Each keystroke's splice of the locked text, and what takes it back recorded on its session unit |
| `locked_text::kept_only`, `SlotSplice::keep_only`, `KeptPlace` | Leaves kept characters out of every unit, shifting its splices (Taiga #1115) |
| `Session::begins_unit`, `took` | The two halves of `keystroke`, so that `type_text` decides each unit before it puts the paste in |
| `Slot::deleted`, `kept_by`, `names` | What is left of a slot once deleted; whether `keep_only` keeps it; whether it is a given kept character |
| `SESSION_FORMAT` 3 | The saved session holds the units as slot splices; format 2 is refused as older |

## How it works

- **One lookup and one insertion per paste** (`session.rs`). `slot_index(cursor)` is the index of the visible slot
  right after the cursor, or the end; tombstones before it stay before the new characters. The characters are gathered,
  `keystroke`'s rule deciding where each session unit begins (after a word, a change of kind or a pause), and go in
  with one `Vec::splice`, so the text after the cursor moves once, wherever the paste goes. Then each unit gets the
  splice that takes its own characters back, a pure delete `{at: index + start, len: count, slots: [], cursor}`: the
  first part on the unit before, if the paste does not begin a unit, and a new unit for each other part.
- **Units are slot splices** (`session/locked_text.rs`, D3079). A slot splice names a run of slots `at..at + len`, the
  slots that take its place and the cursor. Making it returns the splice that takes it back. A keystroke that begins a
  unit pushes an empty one; `backspace`, `delete_forward` and `delete_range` each make one splice through
  `Session::splice`, which records what takes it back on the unit. Undo makes the unit's splices last to first and
  pushes what takes those back onto redo; redo is the same the other way. Moving the cursor makes no splice, as it made
  no copy before: an undo brings back the cursor of the unit's first splice, the one it had when the unit began.
- **Deleting a range is one splice**, not one removal per new character.
- **Leaving kept characters out** (`keep_only`, Taiga #1115). Every state an undo or redo brings back holds the same
  kept characters, removed or not, since no keystroke adds or takes away one. So `keep_only` first asks whether `here`
  refuses any kept character of the locked text; if not, which is every ending but the rare one with a hidden
  character, nothing changes. Otherwise it follows each kept character (`KeptPlace`: where it stands, whether it is
  removed, whether it is left out) from the current state down each stack, splice by splice, without making them. A
  splice's `at` loses the characters left out before it, its `len` those within it, and its slots lose them; its cursor
  loses the visible characters left out before the cursor's slot, whose visible index, their place less the removed
  characters before them, is below it. That is what `LockedText::keep_only` does to each state, so the states undo and
  redo bring back are those it would leave. The work grows with the splices times the kept characters of the stretch,
  not with the units times the length. A unit left with nothing to splice keeps its cursor and stays.
- **The saved session** (`storage/sealed.rs`): `SESSION_FORMAT` is 3. A session of format 2 is refused on recovery as
  `UnsealError::OlderFormat` and stays in the store, as one of format 1 is. Nothing calls `Replica::recover` yet, so
  opening a document is not blocked by one; but beginning a new session saves over it (for #1045).

## Timings and sizes (this laptop, a scratch probe; 32,767 characters into a session of 4 unless said)

| What | Before | After, debug | After, release |
| --- | --- | --- | --- |
| Paste without spaces | 8.9 s (debug) | 3.1 ms | 0.61 ms |
| Paste of words (`"word "` × 6,553) | 1.7–3.9 s (debug, two runs) | 4.2 ms | 0.81 ms |
| Paste of words at the start, before 32,767 slots | 98 ms (release, review) | 2.1 ms | 0.78 ms |
| 26,000 words (`"w "`) at the start, before 65,534 slots | 700 ms (release, review) | 6.4 ms | 3.1 ms |
| Slots held after the paste of words | 107,423,337 (2.58 GB) | 32,769 (about 1.3 MB with its 6,554 splices) | |
| Saved session after the paste of words (`postcard`) | 563,255,602 bytes | 232,524 bytes | |
| Encoding it for `save_session` | 21.9 s (debug) | 17 ms | 0.40 ms |
| `keep_only` leaving one kept character out, after 3 pastes (45,004 slots, 18,003 units) | 14.9 s (release, review) | 7.6 ms | 0.38 ms |
| Undoing all those 18,003 units | | 116 ms | 99 ms |
| Slots the lookups visit for the paste without spaces (the cost guard) | 536,920,062 | 3 | |

"Before" is `origin/main` for the first line and the cost guard; commit `b0510cf2` (the lookup fixed, the copies kept)
for the paste of words and its sizes; the independent review's release measurements of the units as splices before
the paste went in at once, and of `keep_only` rebuilding every state. Undoing all units moves the tail once per unit;
one undo, one Ctrl-Z, moves it once.

## Second opinion (Fable)

For the lookup, Fable compared keeping the index within `type_text` (A), an index kept on the session such as a Fenwick
tree over visibility or a map from local number to slot (B), and a rope or persistent vector (C), and picked A: B and C
add state that every undo, redo and `keep_only` must keep up to date, for a cost that arises within one call; A is local
and the cheapest to reverse. Fable confirmed the index rule, tombstones and a cursor at the end included, and named the
traps: the unit rule must be `keystroke`'s own (a pause of 0 makes every character a unit), an empty paste must leave
redo and the last keystroke alone. Fable found the quadratic `delete_range`, and that A alone left the copies.

For the copies, Fable recommended units of reversible splices, and rebuilding them for `keep_only` by bringing back each
state rather than shifting indices, with the risk that a unit left with nothing to splice must stay. The review then
measured that rebuild at 14.9 s, so the splices are shifted after all, following the kept characters, which are few and
the same in every state; the property test checks it against the copies. Not taken: merging adjacent splices of a unit
(each keystroke stays one splice; a paste of a word is one already), to keep the code small.

## Decisions

- D3079 (current, agreed with the owner on 2026-12-19): session units as slot splices; saved session format 3; format
  2 refused as older, not migrated. It supersedes D3126 in part.

## Assumptions

- A paste reaches the kernel as one `type_text` call: composes' `type_into` passes the whole text of a `replace_text`.
- No saved session of format 2 exists outside development builds (pre-release).
- A session stretch holds few kept characters (the claim's radius of words), so following each of them per splice is
  cheap.

## Tests

- `a_paste_visits_each_slot_a_few_times_not_once_per_character` (`session/tests.rs`): a cost guard that counts work,
  not time (core.md, "Cost"). Before the fix it counted 536,920,062 slots and took 23 s.
- `a_paste_of_words_undoes_and_redoes_a_word_at_a_time` (`session/tests.rs`).
- `a_new_unit_leaves_the_units_before_it_as_they_were` (`session/tests.rs`): no empty splice goes into the unit
  before, which the saved session would hold.
- `a_saved_session_with_units_reads_back_the_same` (`session/tests.rs`): sealed in `SESSION_FORMAT` and unsealed, a
  session with units on both stacks is the same.
- `must_not_break_undo_kept_as_splices_brings_back_what_a_copy_did` (`session/model_tests.rs`, proptest): a model that
  keeps a copy per unit, as sessions did, run beside a session over random typing (spaces and pauses included),
  Backspace, Delete, range deletes, cursor moves, undo, redo and `keep_only` (a third of them leaving nothing out, a
  third one character); after each, the locked texts and the stack sizes agree, and at the end every state on either
  stack comes back. 30,000 cases passed once; planted bugs (units rebuilt in the wrong order, a splice's cursor lost,
  a removed mark not followed, a cursor not shifted, the visible index taken for the place) each failed at once.
- `a_unit_left_with_nothing_to_splice_still_brings_back_its_cursor` (`session/model_tests.rs`).
- `a_saved_session_of_an_older_format_is_named_as_older_and_kept` (`tests/recovery.rs`) now covers formats 1 and 2.
- The existing session tests of the kernel and composes pass unchanged.
- Pasting at the start is measured (above), not tested: no count sees the tail move.

## Mutation testing

`cargo mutants --in-diff` against `origin/main`, as CI runs it. The first full run: 76 mutants, 71 caught, 4
unviable, 1 missed: `count > 0` to `>= 0`, which recorded an empty splice into the unit before; undo brings back the
same, but the saved session differs. `a_new_unit_leaves_the_units_before_it_as_they_were` catches it now. After the
review's fixes: 114 mutants, 109 caught, 4 unviable, 1 missed, an equivalent one: `<` to `<=` where `keep_only` counted
the removed characters before a place, a place no two characters share. It now counts those before it in `kept`,
which stands in the order of the text; `locked_text.rs` again: 41 mutants, 39 caught, 2 unviable.

## Bugs found

- Size 2: undo copies made a paste of words cost memory and saved bytes with the square of its length (fixed here).
- Size 2: `delete_range` was quadratic in the number of new characters deleted (fixed here).
- Size 2 (found by the review): a paste of words in front of existing text moved the tail once per word (fixed here).
- Size 2 (found by the review): `keep_only` leaving a character out rebuilt every state, 14.9 s in release (fixed
  here).

## What could not be run

- The timings come from one laptop; CI does not time them, by design: the guard counts work.
- Not run through the document host and a window (`claudia-server` is being refactored by #1144); composes' tests pass.

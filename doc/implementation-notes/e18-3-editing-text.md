# E18.3 · Editing text: typing, Delete, Enter and Backspace through lock sessions

Task #1052, on the text model of #1051 (`e18-3-text-model.md`). The edits of the first P2P cut, lowered to kernel
primitives through lock sessions as D3120 and D3121 say. The document host of #1044 drives them. Decisions: D3125 (the
lowering), D3126 (the kernel's session pieces), both undecided until the owner agrees.

| Item | Where | What it is |
| --- | --- | --- |
| `SessionChar::{Dot, Local}` | `claudia-core` | A character as a lock session names it: by dot, or by local number if typed in the session |
| `Session::type_text` → `Option<u64>` | `claudia-core` | The first character's local number; numbers are never given twice in a session |
| `Session::move_after`, `delete_range`, `contains`, `caret` | `claudia-core` | The cursor after a named character, a range deleted as one keystroke, the character the cursor is after |
| `Session::before_stretch`, `stretch_ids` | `claudia-core` | The character before the stretch and the kept characters' dots, for the preview |
| `Replica::end_session` → `Option<EndedSession>` | `claudia-core` | The step and each local number's dot; `None` when the session stays saved |
| `ReplaceTextCommand` | `claudia-composes` | Protocol 4's `replace_text`, its characters named as `SessionChar`s |
| `TextTyping` | `claudia-composes` | One per replica: the live session, and `replace_text`, `end_session`, `live` |
| `TypingOutcome`, `TypingError`, `TypingFailure` | `claudia-composes` | The session ended first, the step of its own, the caret; or `NotFound` / the kernel's refusal |

## How a command is lowered

Every edit of the cut is one `ReplaceTextCommand`: delete a range, then put text after a character, or at the head. The
window works out the range and the character (D3120, D3121). Backspace deletes the character before the caret, or at a
paragraph's start its break. Delete deletes the character after the caret, or at a paragraph's end the next break.
Enter puts in a break, after the character before the paragraph's break when at its very start, and at the head for the
first paragraph. `TextTyping::replace_text` then works in this order (D3125):

1. Check that every character named is here. A dot must be in the text or held by the live session, and a local number
   in the live session. If not, the command is `NotFound` and nothing changes.
2. Type it into the live session if the session holds every character named and no break is put in. It is tried on a
   copy of the session, saved, and only then made the live session.
3. Otherwise end the live session and resolve its local numbers to the dots they became.
4. Make one step of its own if a break is put in, or a visible break stands between the caret and the far end of what is
   deleted (`Reach::crosses_a_break`). The step is the delete of the visible characters between the ends, then the
   insert.
5. Otherwise begin a session on `radius` words around what the command reaches, its session stretch cut at visible
   breaks (`session_stretch.rs`), type the command into it and save it.

The session holds visible characters only. So a caret after a tombstone becomes the visible character before it for a
session (`visible_after`), while a step of its own keeps the tombstone's dot. After a new character that the same
command deletes, the text goes where the range was: `delete_range` leaves the cursor there, and the second `move_after`
fails.

## What the kernel changed

`Slot::New` carries its local number, from a counter outside the locked text, so undo cannot bring a number back for a
new character. Slot and `SessionChar` moved to `session/slot.rs`, to keep `session.rs` under 500 lines. `end_session`
computes the names from the slots: the k-th new slot in the order they stand takes the step's counter plus k. Those are
the dots `Primitive::Insert` gives the result's inserts of new characters, the first taking the step's id. `recover`
keeps returning the step only. `Replica::made_result` tells the step an ending that failed after making it made, to be
sent on.

The saved session has a format of its own, `SESSION_FORMAT` 2, apart from the steps' `STEP_FORMAT` (D3126, CHANGELOG).
A session saved in format 1, before local numbers, is refused as `UnsealError::OlderFormat`, told apart from a newer
one, and stays in the store, so the document does not open until it is dealt with. Setting it aside and telling the
person is Taiga #1102.

## Lock entries handed out

Every answer of `TextTyping`, a refusal's included, carries the lock entries the call made (`locks`), in the order made,
as the store keeps them, and `TypingOutcome::began` says that a new session began; `end_session` answers a
`TypingEnding` with the session ended and its release. They come from `Replica::lock_entries_since` and a mark taken
at the start of the call (D3125), which `recover` now uses as well. Tests: `lock_entries.rs` (a command that ends one
session and begins another hands out the release and the new claim the store now holds, in order; a keystroke none; an
edit of a break the release only), `failing.rs` (a claim made before a failed save; a release made before a failed
ending, handed out once), and the convergence property, where everything a device hands out must be exactly the lock
entries of its own opening.

## Found while building

- **A session's characters can vanish from the text.** In the convergence property, a step that a session held turned
  pending behind a claim that won over the session's (D3062). Its characters were hidden on the replica, and the next
  keystroke after them was refused as `NotFound`. Characters the live session holds now count as here (D3125). Outside
  the session only the text counts, and a command naming a hidden character after the session ended is `NotFound`, with
  the ended session. In the cut this is a race: the host ends a session whose claim lost (#1044). Regression:
  `at_once.rs`, `a_session_types_on_after_characters_a_claim_hid` (the proptest seed committed then no longer
  reproduces it, since the property's events changed).
- **A failed ending was typed into, and its result made twice** (the coordinator's review). The kernel's ending made
  the step, then the release or forgetting the saved session failed. The session stayed live and took the next
  keystrokes, and the next ending made a second result. Now `TextTyping` marks a failed ending, never types into that
  session, shows no live session meanwhile, and finishes the ending on the next command or ending; the error carries
  the step made (`TypingError::made`). Fable chose the flag in `TextTyping` over refusals in the kernel's `Session`: an
  ending of a session that changed nothing sets no result id and can fail all the same. Tests: `failing.rs`.
- **An empty command begins a session.** `replace_text` with no range and no text, at a place the live session does not
  hold, ends the live session and claims the new place. That is what `look` should do when the caret leaves the locked
  text (D3028), so it is kept. The document host may use it, or call `end_session` alone.

## Tests

`crates/claudia-core/tests/locks/session_names.rs` and `session_chars.rs`: local numbers, undo and redo of them, the
names at the end, the cursor after each kind of character, the head, a removed kept character's tombstone, the caret,
`contains`, a range in either order, a range with an end outside, one undo unit for a range after a Backspace, and the
stretch's ids.

`crates/claudia-composes/tests/text/typing/`, on kernel replicas with "¶hello world¶second line":

- `sessions.rs`: a keystroke begins a session in the caret's paragraph, typing on stays in it, Backspace and Delete in
  it, a selection typed over, typing elsewhere ends it and claims anew, `NotFound` changes nothing, `Held`, saved before
  returning (reopened and recovered), a tombstone caret, a caret the command deletes, the head before the first break.
- `breaks.rs`: Enter, Enter at a paragraph's very start (the text keeps its paragraph's id), Enter at the head,
  Backspace at a paragraph's start, Delete at its end with a caret typed in the session, a selection across a break with
  a local end, and Enter refused below a held end (D3121's cost).
- `at_once.rs`: D3121's two scenarios, the end of one paragraph and the start of the next typed in at once, and
  Backspace joining a paragraph whose end someone else holds. Also the hidden characters above.
- `failing.rs`, over a store that fails when told to (`failing_store.rs`): a keystroke, a first keystroke, an ending
  that cannot be stored; an ending that failed after its step, before or after its release, finished once.
- `convergence.rs`, the story's marked property
  (`must_not_break_devices_that_edit_a_text_at_once_end_with_the_same_text`). Three devices edit, type at their
  caret by local number, press Backspace over ranges named by local numbers, join paragraphs, go idle and sync their
  steps and lock entries in a shuffled order. After every command the device must show what a plain-string model of
  the command gives (`model.rs`): its text with the live session's preview spliced in, the command applied by offsets.
  A command that ended the session is modelled on a copy of the device ended alike, since the release may show steps
  that were pending behind its claim. At the end all sessions end and all meet, and every replica shows the same text,
  paragraphs and pending steps, none hidden. A second property, `devices_whose_stores_fail_at_times_...`, makes stores
  fail and work again; at its end each device recovers, which releases a claim made before a failed save (#1044). The
  model leaves out the race of a claim that won and hid a step the session holds characters of, a refused command that
  wrote a step or a lock entry, and one that left an ending unfinished. Over 500 cases of the first version there were
  about 2300 steps of their own, 1900 keystrokes in a session, 160 sessions ended by an edit elsewhere and 180 refusals
  as held, and pending steps in 70% of cases. 8 × 1500 cases of each property passed without the divergence's seed.

`cargo mutants` on the six source files changed: 209 mutants, 155 caught, 4 timeouts (loops in `session_stretch.rs`,
caught), 46 unviable. Two survivors got tests (another author in the live session's words; the delete's ranges of
consecutive dots). The cursor a new session begins with is tested after a failed save, so it needs no exclusion.

The kernel's own convergence harness lives in `claudia-core/tests/` and cannot be used from another crate. So this
property is the crate's own, built like #1051's; the coordinator agreed that it counts as the convergence harness.

## Assumptions

- One `TextTyping` per replica (one lock and one saved session per device, D3067). The author is part of each command,
  so another author's command ends the live session.
- The radius is given by the host (D3028: a parameter read from a text file). Words are cut at white space.
- Typing over a selection makes two undo units in the session, the delete and the typing.
- The answer's caret for a command in a session is the character the cursor is after, so a caret after a tombstone reads
  back as the visible character before it (D3123's text anchor to offset to text anchor).

## Left open

A step can diverge when it names a character of a step that is hidden, pending behind a third device's claim: a
session's result inserts after such a character, but its parents leave the hidden step out. A replica that receives
the result before the hidden step then drops the insert for good, so the replicas end with different text. The
strengthened convergence property found it; Taiga #1115 fixes it in the kernel, with the reproduction and seed from the
notes, and until then the seed is kept out of this branch's regressions.

`TextTyping::new(branch, radius)` binds the typing to one branch. Going apart and coming back (D3120, Taiga #1063)
moves a device's typing to its offline branch and back, so the host needs to change the branch, ending the live
session first; that is #1044's and #1063's to build.

## Not done here

- From D3120's list, for #1044: the hand-over at the longest time, learning that the live claim lost, what a session
  undo or redo changed for events, and the call for a device apart. `TextTyping` shows the live session read-only, so
  session undo and redo, which must save as typing does, are methods #1044 adds to it.
- Also for #1044: a claim made before the saved session failed to be stored stays until `recover` (the kernel's rule);
  a host that meets a store failure should recover. While an ending is unfinished the host has no session to preview.
- Enter at a paragraph's very start answers the new break as the caret; the window keeps its own after the paragraph's
  break (D3125). A flag in protocol 4 is #1053's call.

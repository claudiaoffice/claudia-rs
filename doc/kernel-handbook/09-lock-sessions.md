# 9 · Lock sessions

## The problem

Ana types fast and makes mistakes. In "hello world" she puts the caret after "hello" and types ",teh", sees the
typo, presses Backspace twice and types "he". Eight keystrokes for four characters that stay: ",the".

If each keystroke were a step:

- the history would hold every typo, and every other device would receive it, typo and correction;
- every keystroke would be a step chunk of its own, and a person typing a page would make thousands of steps;
- every keystroke would take a stamp and a place among concurrent inserts, so two people typing near each other could
  interleave more.

And the lock of chapter 8 has to be claimed and released somewhere. The P2P design ties the two together: the person
who types holds the words around the caret, and the others see a **preview** of what they type (decision 26).

## What the kernel does

### Typing goes into the locked text

At the first keystroke the host begins a **lock session** (D3028). The session claims a stretch of text around the
caret (the radius, n words, is the app's to choose; the kernel takes ids) and keeps the **locked text** privately on
the device: the kept characters by their dots, each with a removed mark, and the new characters, which have no dots
yet (D3068). The others see the locked text as the preview. Nothing goes into the history while the session lasts.

When the session ends, its **result** becomes one step on the claim's branch: one insert per stretch of new characters,
and at most one delete (D3028, D3068). Then the release follows it. Characters typed and deleted again never get dots.

Worked through (`typing_and_deleting_in_a_session_leaves_only_the_result` in `tests/locks/sessions.rs`):

```
hello world            Ana begins a session on "lo w", caret after "lo"
                       the claim holds "lo w" and the "l" before it
preview   lo w
type ",teh"            lo,teh w
Backspace, Backspace   lo,t w
type "he"              lo,the w      ← what Ben sees
end session            one step:  Insert ",the" after the "o" (A5)
                       then the release
text      hello,the world
```

Ben's laptop receives one step with one insert of four characters, and shows "hello,the world".

Deleting old characters gives one delete. In `removing_old_characters_leaves_one_delete_and_the_edge_stays`, Ana
deletes all of "lo w" in the session and types "ab". The result is one step: insert "ab" after the "w" (a tombstone
by then; the insert goes after the kept character before it), and delete `A4`–`A7`. The text is "helaborld".

### What a session holds

A session claims the visible characters of its stretch, cut to the end of the text, **and the character before
them**, and the deleted characters among them (D3068). Typing at the very start of the stretch goes after the
character before it, so that character must be held too, or Ben could insert at the same place.

Worked through (`a_session_holds_its_stretch_and_releases_after_its_result`): Ana's session on "lo w" holds the "l"
before it. Ben's laptop, which knows the claim, refuses his "X" after that "l" with `MakeError::Held`. An insert after
the "e" before it is allowed.

### The result is made once, and never refused

`end_session` makes the result unchecked for held parts (D3065, D3068). If Ana's claim lost to an earlier claim, or
expired, or an owner released it, refusing the result would throw away her typing. Instead it is made, and where her
claim lost it is pending behind the winner (chapter 8; `a_session_whose_claim_lost_still_leaves_its_result_pending`).

The host saves the session as it goes (`save_session`). The store keeps one saved session (D3067). The saved session
records the claim, the branch and, before the result is made, the result's id. A step with the recorded id counts as
the result only if its author and payload are the result's, so ending again after a store failure or a crash never
makes the result twice.

### After a crash: recovering in the next opening

A crash ends the opening, and the next one has a new id (chapter 1). So the program keeps, beside the document's
store, the list of its openings that did not close cleanly: an opening goes on the list before its first claim and
comes off once its claims are released. Before any editing, the new opening calls `Replica::recover` with that list
(D3074). It ends the saved session, if any, as a step of the current opening, then releases every claim not released
of the openings named, and returns the step and the releases, to be sent. It releases exactly the openings named, the
current one only if named (`recovering_releases_the_claims_of_the_openings_named_and_no_others`). The kernel does not
check who releases a claim, so a release made in one opening for a claim of another counts.

Worked through (`a_session_left_by_a_crash_is_recovered_onto_its_branch_in_the_next_opening` in
`tests/locks/sessions.rs`):

1. In opening `A`, Ana types "!" into "hello world" in a session; the host saves it; Ben has received her claim. The
   laptop crashes.
2. Her program opens the document again, in a new opening `A'`. The claim is there (it was stored before it was sent).
   It is another claimant's now, Ana in opening `A` (chapter 8), so it refuses her new typing in the held part in `A'`
   until it is recovered.
3. `recover(&[A])` makes the result as a step of `A'`, "hello! world", then the claim's release, also in `A'`.
4. On Ben's laptop the result is another opening's step behind Ana's old claim: hidden until the release, which
   follows at once. Then his text reads "hello! world" too.
5. The result is on the undo stack of Ana in `A'`: she can undo the recovered typing, but nothing from before the
   crash (chapter 7). A second `recover` finds nothing left.

The old claim made the result pending, so pruning keeps it for good (D3032): one claim per crash
(`recovering_leaves_one_claim_kept_for_good_per_crash`). The owner accepted that; making the result under the crashed
opening's id instead would use an id again (D3074).

A crash while recovering is recovered with the one before
(`a_crash_before_the_last_one_was_recovered_is_recovered_with_it` in `tests/recovery.rs`). The second opening makes
the result, then crashes before it releases anything. The third opening names both earlier openings, finds the result
the second made by the id the saved session recorded instead of making another, and releases the session's claim and
a claim handed over before the first crash.

### Times: idle, longest, pause

A session ends after an **idle** time without a keystroke, and at the latest after a **longest** time, when its lock is
handed straight over to a new session (D3028, D3069). `Session::is_over` tells the host; ending and handing over are
the host's. When the caret leaves the locked text (a click, the arrow keys, typing past its edge), the host ends the
session and claims the new place at once, so the lock moves with the caret.

The times are whole seconds, set by the host (`Replica::set_lock_times`); the defaults are a first guess for experiment:
idle 5 s, longest 120 s, pause 2 s. The longest time also says how old a claim may be and still refuse a step (chapter
8).

### Undo inside a session

While a session is live, Ctrl-Z works on the locked text, a word, a series of deletes, or what was typed before a
**pause** at a time; a keystroke clears redo
(`undo_in_a_session_takes_a_word_or_a_pause_at_a_time_and_a_keystroke_clears_redo`):

```
type "ab", " cd" (at 1 s), "e" (at 9 s)    preview  loab cde w
Ctrl-Z   what came after the pause         loab cd w
Ctrl-Z   a word                             loab w
```

When the session has nothing left to undo, Ctrl-Z ends it and goes on in the history, where the whole earlier session
is one unit (chapter 7; `ctrl_z_with_nothing_left_in_the_session_ends_it_and_the_session_is_one_undo_unit`).

### Sessions and branches

A session on a branch restored from a checkpoint and not started yet claims nothing: nobody else can be there, and its
result starts the branch (D3061). Offline, sessions run the same way, and their results are steps on the offline
branch (D3028). Before the host switches a person to another branch, it ends their session on the branch they leave.

## Why this way

**Every keystroke a step.** Thousands of steps, every typo on every device, and short step chunks that interleave more.
The spike showed that sessions make steps fewer and larger (D3028).

**Holding only the stretch.** Ben could then type right at the start of Ana's stretch, after the character before it,
which is the same place Ana types at. The cost of holding that character: Ben's delete of it is held too, and two
sessions side by side overlap on it. A finer claim, of the anchor alone, that only inserts after it would touch, is left
for when the app claims words (M3; D3068).

**Checking the result for held parts.** A result refused because its claim lost or expired would lose typing. Making
it pending loses nothing (D3068).

**Making the result without recording its id first.** After a crash between making the result and clearing the saved
session, recovery would make it a second time (D3068).

**Releasing at once when saving the session fails.** The store that just failed would most likely fail the release
too (D3068).

**Finer times.** Times finer than a second would need milliseconds, for keystrokes only. With whole seconds, a pause of
one second would cut a word at every tick of the clock, so the pause defaults to two (D3069).

## Decisions and tests

- D3028: typing happens in lock sessions; the result is a few inserts and at most one delete.
- D3065: a session's result is not checked for held parts.
- D3067: the store keeps one saved session.
- D3068: a session holds the character before its stretch; its result is made unchecked, once.
- D3069: lock times are set by the host: idle, longest and pause.
- D3074: recovery in the next opening releases the claims of the openings named; supersedes D3068 in part.
- Tests: `tests/locks/sessions.rs`; `tests/recovery.rs` (a session ended again after its store failed, or recovered
  after two crashes, leaves its result once).

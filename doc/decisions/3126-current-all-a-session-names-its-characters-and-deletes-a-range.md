---
id: D3126
title: "A lock session names its characters by dot or local number, deletes a range as one keystroke, and tells what its ending named"
status: current
applies-to: all
date: 2026-12-18
round: "E18.3 composes: text, editing text through lock sessions (#1052)"
supersedes: []
superseded-by: []
---

# D3126 · A lock session names its characters by dot or local number, deletes a range as one keystroke, and tells what its ending named

The kernel's `Session` gets the pieces D3120 lists for the edits ("What it changes", the kernel's `Session`), in these
shapes:

- **`SessionChar`**: a character as a session names it, `Dot(dot)` for a kept character or the character before the
  stretch, or `Local(n)` for a character typed in the session. A new slot keeps its local number. The number comes from
  a counter of the session, outside the locked text that undo brings back, so it is never given twice in a session: a
  number undone and still held by the window names no other character. A redo brings back the old numbers. Local
  numbers are `u64`, as a dot's counter.
- **`move_after(Option<SessionChar>) -> bool`**: the cursor right after a character of the locked text, after the
  character before the stretch at its start, or at the head (`None`) when the stretch starts there. After a kept
  character the session deleted, the cursor goes where its tombstone stands. For any other character it returns false
  and the cursor stays.
- **`delete_range(first, last, time) -> bool`**: deletes the characters of the locked text from one end to the other,
  in either order. It is one keystroke, so one undo unit or part of a series of deletes within the pause, as Backspace
  is. The cursor goes where the range was. It returns false, deleting nothing, when an end is not in the locked text.
- **`contains`**, **`caret`** (the character the cursor is after), **`before_stretch`** and **`stretch_ids`** (the kept
  characters' dots, deleted ones included, for the preview's character range).
- **`type_text`** returns the first character's local number, `None` when nothing was typed.
- **`Replica::end_session`** returns `Option<EndedSession>`: the step made, if any, and `names`, each new character's
  local number with the dot it became, in the order they stand. The k-th takes the step's counter plus k, as
  `Primitive::Insert` names them. `None` means the session was not ended and stays saved: its branch lost its heads.
  That case is not reached, but a caller must not drop a session still saved.

**Notes.** *Names.* D3120 writes `remove(from, to, time)`. "Remove" is a glossary word (an owner taking someone out of a
document), and "span" is an _avoid_ word for runs and styled words. So the method is `delete_range`, after the kernel's
`DotRange` and `delete_forward`. The decision's sketch is kept; only the name differs. *Why one keystroke.* Backspace
pressed five times reaches the core as five commands, each deleting one character. As five units they would undo one at
a time, where `backspace` today makes one unit of a series. *Why `Option`.* Before, `Ok(None)` meant both "changed
nothing" and "not ended, still saved". A caller that dropped the session on it would begin a new one over the saved
result (Fable).

*The saved session's format changes.* A slot of a new character carries its local number, and the session its counter.
So the saved session gets a format of its own, `SESSION_FORMAT`, its first byte, apart from the steps' `STEP_FORMAT`.
It is 2 now: 1 was the steps' format, which saved sessions shared before. An older saved session is refused as
`UnsealError::OlderFormat`, told apart from a newer one and from bytes that are no session, and it stays in the store.
Setting such a session aside and telling the person is Taiga #1102. No migration, since none was stored outside
development (CHANGELOG). D3120 named this cost.

*Left to #1044*, from the same list: the hand-over at the longest time that claims before it releases, learning that
the live claim lost, what a session undo or redo changed for events, and the call for a device apart.

*Tests.* `crates/claudia-core/tests/locks/session_names.rs` and `session_chars.rs`.

Amended 2026-12-19 with the owner's agreement to the name (Taiga #1124), wording only; D3126 itself stays undecided:
protocol 4's `Span` became `CharRange`, so the preview's span became its character range (D3136).

Agreed by the owner on 2026-12-19, as written (decisions review).

Superseded in part, 2026-12-19, by D3079: the saved session's format is 3, which keeps each session unit as slot
splices, and a session of format 2 is refused as older, as one of format 1 is. What stands: the saved session has a
format of its own, apart from the steps', and an older one stays in the store.

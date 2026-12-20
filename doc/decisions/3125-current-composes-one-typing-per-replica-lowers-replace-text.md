---
id: D3125
title: "One typing per replica lowers replace_text: into the live session, a new session in one paragraph, or a step of its own"
status: current
applies-to: composes
date: 2026-12-18
round: "E18.3 composes: text, editing text through lock sessions (#1052)"
supersedes: []
superseded-by: []
---

# D3125 · One typing per replica lowers replace_text: into the live session, a new session in one paragraph, or a step of its own

The edits of composes are protocol 4's one typing command, `replace_text { after, remove?, text }` (§3f; M3 answer 2).
In `claudia-composes` it is `ReplaceTextCommand { author, sequence, after, delete, text }`, its characters named as a
lock session names them (`SessionChar`, D3126). The typing window works out Backspace, Delete, Enter and a selection
into it, as D3120 and D3121 say. The core has no keystroke helpers.

`TextTyping` lowers it. A replica has one, since a device holds one lock and keeps one saved session (D3067). It holds
the live session, if any, and is driven with the replica in each call:

1. **Not found.** Every character named must be here. A dot must be in the text or held by the live session, and a
   local number must be in the live session. Otherwise the command is refused as `not_found` and nothing changes.
2. **The live session.** If the live session is in the same text, of the same author, holds every character named, and
   no paragraph break is put in, the command is typed into it. That is a range delete, the cursor after `after`, and
   typing. It is tried on a copy of the session, which replaces the session only when it holds everything.
3. **Ending.** Otherwise the live session ends (D3028). Its local numbers become the dots they were named
   (`EndedSession::names`). Beyond the session only the text counts: a dot not in the text is `not_found`. If that is
   known before the ending, nothing changes; after it, the ended session is returned with the refusal.
4. **A step of its own.** If the text holds a paragraph break, or a visible break stands between the caret and the far
   end of what is deleted, the command is one step (D3121). The step deletes the visible characters between the two
   ends and inserts the text after `after`. The second clause covers a range across a break, and a caret and range in
   two paragraphs.
5. **A new session.** Otherwise a session begins on `radius` words on each side of what the command reaches, from the
   caret to the far end of what is deleted. Its session stretch is cut where a visible break stands, so it never holds
   one, and the characters before the first break (D3073) are a session stretch of their own. Then the command is
   typed into it.

Every command taken into a session is saved (`Replica::save_session`) before `replace_text` returns, so a letter the
window has an answer for survives a kill (D3120). The answer's caret is the character the session's cursor is after:
the last character put in, or `after`. For a step of its own it is the step's last character put in; for a delete
alone, the visible character before `after`, which the delete may have taken. A
refusal by the kernel (`Held`, protocol 4's `locked`) or a store failure carries the session ended before, so that the
document host still sends on its step and release.

**Lock entries handed out.** The document host sends on only what the kernel hands out (#1088), so every answer of
`TextTyping` carries the lock entries the call made, in the order made, as the store keeps them: the release of the
session it ended, then the claim of the one it began, and `began` says that a session began. A refusal carries them
too: a release made before forgetting the saved session failed, or a claim made before the new session could be saved,
which holds until recovery. They are read from the kernel as every entry of this opening made since a mark taken at the
start of the call (`Replica::lock_mark`, `Replica::lock_entries_since`), as `recover` reads its releases. Only this
opening makes entries of its own, so no received entry is among them. Fable chose this read over each kernel call
returning its entry: those calls cannot hand out an entry made before they fail.

**Enter at a paragraph's very start.** D3121 keeps the caret after the paragraph's break. The core cannot tell this
command, `{ after: <the character before that break>, text: "¶" }`, from Enter at the end of the paragraph above, so it
answers the new break as the caret, as for any text put in. For Enter at a paragraph's very start the window keeps its
caret after the paragraph's break and passes over the answer's caret. Whether protocol 4 gets a flag for it is #1053's.

**A failed ending.** When ending the live session fails, perhaps after its result was made and its claim released, the
session is never typed into again: the next command, and the next `end_session`, finish the ending first. The error
carries the result if the failed ending made it (`TypingError::made`, from `Replica::made_result`), since it is
delivered here and must reach the others; the session has not ended, so the names wait for the ending. Until then
`TextTyping::live` shows no session: its claim may be released and its result made, so its preview means nothing any
more, and the typing window draws its own edits anyway (D3120).

A caret after a character deleted before the session began is made visible: the session takes the visible character
before it, or the head. A session holds visible characters only. A step of its own keeps the deleted character's dot,
which the kernel takes. After a character that the same command deletes, the text goes where the range was.

**Notes.** *Why one entry.* Protocol 4 keeps one typing method, and a plan for the host to carry out cannot work: the
names of a session exist only once it ended, and the next session stretch depends on them (Fable). *Why per replica.*
Two typings with sessions in two texts would overwrite each other's saved session (Fable). *Why a step of its own for a
caret and range in two paragraphs*, not a refusal: `make` checks held parts where the step is made (D3065), the step
converges, a refusal would need a new protocol error, and a window never sends such a command. *Why the live session's
characters count as here.* The convergence property found it: a step can turn pending behind a claim that won over the
session's (D3062), so its characters are hidden on the replica, while the session that holds them goes on until the
host learns the claim lost (#1044). *Why save inside.* `begin_session` already saves inside the replica, and "saved
before answered" then cannot be forgotten and is tested.

*Rejected.* Keystroke methods in the core (Enter, Backspace), which would duplicate the window's rules (coding standards
§3, behaviour exists once). A typing per text. Refusing a command whose caret and range are in two paragraphs.

*Costs.* Typing over a selection is two undo units of the session, the delete and the typing, where a word processor
makes one. Ending and beginning reads the text once (O(n)). A `not_found` after the ending happens only in the race of a
lost claim, before the host ends the session.

*Second opinion (Fable), on a failed ending.* It chose a flag in `TextTyping` over refusals in the kernel's `Session`:
an ending of a session that changed nothing sets no result id yet can fail, and `undo` returning false already means
"end the session, then undo steps". The step comes from a public `Replica::made_result`, not a new error type of
`end_session`, so `recover` is untouched.

*Second opinion (Fable).* It agreed on the shape and on one entry point, and made five changes, all taken: one typing
per replica; every `not_found` decided before anything changes; a caret inside the deleted range goes where the range
was, tried on a copy of the session; a caret after a tombstone made visible; and `end_session` telling an ending apart
from a session that stays saved (D3126). It found the step of its own for two paragraphs sound.

*Tests.* `crates/claudia-composes/tests/text/typing/`: `sessions.rs` (typing, Backspace, Delete, a selection, typing
elsewhere, not found, held, saved, a tombstone caret, the head), `breaks.rs` (Enter, Enter at a paragraph's very start
and at the head, Backspace at a start, Delete at an end, a selection across a break, Enter refused below a held end),
`at_once.rs` (D3121's two scenarios, and a session typing on after characters a claim hid), and `convergence.rs` (three
devices at once).

Agreed by the owner on 2026-12-19, as written (decisions review), with typing over a selection as two undo units.

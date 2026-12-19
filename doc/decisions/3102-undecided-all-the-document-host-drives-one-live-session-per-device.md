---
id: D3102
title: "The document host drives one live session per device: who types, who is refused, and when a session ends"
status: undecided
applies-to: all
date: 2026-12-19
round: "E18.2 M2: lock sessions in the document host (#1044)"
supersedes: []
superseded-by: []
---

# D3102 · The document host drives one live session per device: who types, who is refused, and when a session ends

Each document host keeps one `TextTyping` for its document's text, with the window its live session belongs to: the
window that typed last (D3120). The rules live in `host/document_host/sessions.rs`.

- **An edit of another window** is refused with `locked` (holder: the other window) when it touches what the live
  session holds: a character it removes, or the character it puts text after; an `after` that puts no text in touches
  nothing (D3121). The session holds the character before its stretch and every character from there to the last of
  its stretch, tombstones included (`TextTyping::touches_live_session`). Any other edit takes the lock over: the live
  session ends first (its window gets `named`), and the edit is made.
- **The session ends** at the idle time; when its window detaches; when its window's caret (`look`) leaves it, that is
  when it is neither a character of the locked text nor the character before the stretch (the next keystroke claims
  anew); at Ctrl-Z in its window with nothing left to undo in it; when its claim lost (D3062); when the device goes
  apart (D3077); and when the document host closes, so that the opening closes cleanly. Another window's `look` or
  Ctrl-Z changes nothing.
- **At the longest time** the session is handed over (D3076), and its window types on into the new one.
- **A lost claim** is checked after every request that may have made one lose: a lock entry received, steps received
  (they may deliver lock entries that waited for them), an edit that began a session and a session hand-over (a claim can be
  born lost: one that lost is ignored where a claim is made, yet may beat the new one, D3062). The session then ends at
  once: its window gets `named`, then `waiting { step }` if its result is pending behind the winner.
- **Time.** The core is told `HostNow { wall_seconds }` with every request (D3081) and reads no clock. `tick(now)` does
  what is due, and `deadline()` says when it is due next (`Session::deadline`). The thin task reads the system clock and
  wakes at the deadline, a second at most, so that a clock set back holds up no session for long.
- **What a request gives** (`HostOutput`): each window's events in order, and the steps and lock entries made here, in
  the order made, for the connections (#1059, #1060). Steps made here also go to every window as
  `StepsDeliveredInterim` until #1053's text events. A store that fails closes the document (D3093) and answers
  `DocumentClosing`.

**Notes.** *Second opinion (Fable).* Agreed with the shape, and found what is taken above: refusing by what the
session holds rather than by the claim alone, returning what was made with each call rather than collecting it, checking
for a lost claim after a begin and a session hand-over too, ending the session at close, a `look` of another window changing
nothing, and a cap on the wait. It suggested reading the holds from the claim; the session's own characters
are used instead, so that a session that claims nothing (apart) is refused alike.

*Window undo.* Ctrl-Z through a window is not in the cut's protocol (skeleton §6). `DocumentHost::undo` is built and
tested; no window request sends it yet.

*Ctrl-Z and the idle time.* An undo in a session clears its last keystroke's time, so the idle time then counts from
the session's start, and the next tick may end the session. That is the kernel's rule, kept here.

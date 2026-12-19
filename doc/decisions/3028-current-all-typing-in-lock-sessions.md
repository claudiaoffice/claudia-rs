---
id: D3028
title: "Typing happens in lock sessions"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3028 · Typing happens in lock sessions

The text lock of ±n words around the cursor (D11) is claimed at the first keystroke, and typing goes into a **lock session**, which keeps the **locked text** privately on the device. Others see a preview of it; characters typed and deleted again never get ids; at release the session becomes a few inserts and at most one delete, and the history keeps that result. Presence area and lock area are the same. When the cursor leaves the locked text (by a click, by moving with the keys, or by typing past its edge), the session is released and the new place claimed at once, so the lock moves with the cursor. A session also ends after an idle time, and at the latest after a longest time, when the lock is handed straight over to a new session. The session is saved on the device as it goes, outside the history; after a crash it is released as the session's result. Offline, sessions run the same way; their results are steps on the offline branch. The idle time, the longest time and the radius are parameters of the kernel; the host reads them from a text file.

**Notes.** From the spike (`spikes/peer-text/src/lock.rs`): sessions make steps fewer and larger, and keep what was typed and deleted again off every other machine. The kernel does no I/O, so it cannot read the file; the file comes with the server's settings in M2, and the values need practical experiments. P2P design, decision 26. Grilling of #1008, Q10, Q15 and Q15b. Amended 2026-12-16 with the owner, wording only: "working copy" became "locked text" and "the session", since the glossary keeps "working copy" away from a replica (E18.1, Taiga #1014); "run inserts" became "chunk inserts" (Taiga #1022). Amended 2026-12-18 with the owner, wording only: "chunk inserts" became "inserts", since the text model has a text chunk of its own (Taiga #1051).

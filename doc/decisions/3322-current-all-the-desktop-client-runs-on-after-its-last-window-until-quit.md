---
id: D3322
title: "The desktop client runs on after its last window is closed, until the person quits"
status: current
applies-to: all
date: 2026-12-30
round: "E18.12 The Linux desktop client (Taiga #997)"
supersedes: []
superseded-by: []
---

# D3322 · The desktop client runs on after its last window is closed, until the person quits

1. When the last window is closed, claudia runs on and passes on what is new, in both directions.
2. The first time this happens after a start, a notification says so and offers to quit.
3. *File ▸ Quit* and logging out end it. Starting any of the three apps opens a window again.
4. Quitting closes the windows at once. The program ends when the core has closed its documents, or after a time limit; what that leaves, the next start recovers.

**Notes.**

*Why.* Ana writes a paragraph and closes the window. If claudia ended with it, Ben would get the paragraph only when she next opens claudia.

*Rejected.* (a) Ending with the last window: simpler and easier to see through, but others wait. (b) A tray icon: GNOME has none without an extension.

*Follows.* Once the notification is gone, nothing in GNOME shows that claudia is running; the owner knows this. An update has to end a claudia that runs without a window, or the old one
takes the next start: for the story on packages. Goes beyond D3091, which keeps the documents open while the program runs.

The design is in `doc/notes/e18-12-architecture.md`. Agreed by the owner on 2026-12-30.

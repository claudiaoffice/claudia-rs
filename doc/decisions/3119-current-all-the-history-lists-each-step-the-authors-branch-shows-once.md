---
id: D3119
title: "The history lists each step the author's branch shows, once, in the order it came to be shown"
status: current
applies-to: all
date: 2026-12-23
round: "E18.2 the web UI opens a document from the Rust core, with history (slice 3)"
supersedes: []
superseded-by: []
---

# D3119 · The history lists each step the author's branch shows, once, in the order it came to be shown

1. A step gets its line when the branch the device's author is on shows it. A step hidden behind a claim gets it at the
   release, and one on another branch when that branch is merged. A refused step gets none.
2. The order is the one in which the steps came to be shown on this device, not that of their times. A line stays where it
   is, and is not taken away again.
3. `log` gives the newest lines, 200 unless it is asked for 1 to 5,000, oldest first. A live lock session goes on: what is
   typed in it has no line yet.
4. Each new line is one `command` event for every window, sent after the text event that shows the change. `cause` is the
   request that made the step, for its own window only (D3011).
5. A line has its author's name as the device knows it when it is asked: the author's own, or the one another device's
   presence gave (D3162).
6. A window's channel holds 128 events instead of 64 (D3092), as a step now sends two.

**Notes.**

*Why.* The history then says what the page shows. A step that waits would otherwise be told before its words are there, and
the note of D3134 already says that it waits. Order by time would put a colleague's line above lines read before, and clocks
of two devices differ.

*Rejected.* (a) All steps as delivered: it shows words that are not in the text. (b) Order by time, as above. (c) The view of
the author with their own waiting steps in it: their line would come before the words do for everybody else.

*Second opinion (Fable).* Agreed, and asked that the document host keep only the numbers of the steps, and that one change
which brings many steps be one event inside the program, so that a merge does not overflow a window's channel.

*Limits.* The order is not stored. After a restart it is that of delivery, so a step that waited may stand further up than
before. Names of people on other devices are not stored either (Taiga #1081): until they connect again, their lines say
"Someone on another device". Above 5,000 lines a window shows the newest 5,000.

*Supersedes D3092 in part*: the size of a window's channel of events.

Agreed by the owner on 2026-12-23, as written.

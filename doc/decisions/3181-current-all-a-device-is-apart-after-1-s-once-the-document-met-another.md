---
id: D3181
title: "A device counts itself apart after 1 s without a caught-up connection, once the document met another device"
status: current
applies-to: all
date: 2026-12-20
round: "E18.9 Offline and back, for the first P2P cut (Taiga #1063)"
supersedes: []
superseded-by: []
---

# D3181 · A device counts itself apart after 1 s without a caught-up connection, once the document met another device

A device counts itself apart for a document when no connection of that document has been caught up for 1 s. It does so
only if the document has met another device here before: a connection of it once caught up here, or the replica came as
a first replica. That fact is kept as `has_met` in the author's place (D3183). The document host's core decides it, and
reads no clock: it says whether it waits to go apart, and its task counts the grace on the monotonic clock, from the
moment it began to wait, and tells it when the grace is over; a connection caught up meanwhile stops the grace.

The windows are told `connected` with both facts: connected once a connection caught up (D3164), apart once the grace
is over (D3129); never both. A lone document never shows the "Not connected" bar.

**Notes.** The owner's answer to the design skeleton's Q1, 2026-12-18 ("Agreed, option (d)"). A document that never met
anyone cannot be on another device, so typing on main there loses nothing, and the one-device tests (#1057) exercise the
kernel's claims. The 1 s grace keeps a moment between two connections from forking the text (D3161's "twice", a dropped
slow connection, a peer's host restarting); 3 s quiet (D3164) plus 1 s leaves under a second of the scenarios' 5 s.
Rejected: apart whenever nothing is caught up, lone devices included; only after this opening was connected; only when
device addresses were given (the last two can merge two devices' typing on main, the case #1099 rejected). #1064 measures
the grace. Taiga #1063.

Amended by D3226 (Taiga #1210, 2026-12-23): a document whose file came from elsewhere has met another device too.

Amended by D3218 (Taiga #1246, 2026-12-28; undecided until the owner has read it): once the last place that has the document is removed, the device no longer
counts itself apart, until the document meets another device again.

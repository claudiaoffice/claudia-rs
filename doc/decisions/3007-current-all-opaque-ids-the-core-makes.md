---
id: D3007
title: "Things are named by opaque ids the core makes"
status: current
applies-to: all
date: 2026-12-15
round: "E18.0 Protocol 4, part 1: the rules"
supersedes: []
superseded-by: []
---

# D3007 · Things are named by opaque ids the core makes

Every thing a command addresses has an id that the core gave it when it was made: characters, paragraph markers, the
rows and columns of sheets and tables, objects, slides, sheets, layouts, styles, lists, names, bibliography entries,
fields. On the wire an id is a string. A client keeps ids and sends them back; it never makes one, never compares one
except for equality, and never computes with one.

Where a place in an ordered list is needed (a new slide after another, a sheet before another), the client names the
neighbour (`after: <id>` or `after: null` for the first place). The core makes the position key (P2P design,
decision 8); position keys never travel to the client.

**Notes.** A position moves when somebody else edits; an id does not, so two edits made at once can both apply (P2P
design, decision 8). Keeping ids opaque leaves their form to the kernel (M1), so the protocol does not change when the
kernel stores them differently (step chunks, device id and counter). Rule R3 of `doc/protocol/protocol-4.md`; agreed with the owner, 2026-12-15.

Superseded in part, 2026-12-15, by D3013: a character's id is `[series, counter]`, and a client may count within an id series.
What is gone: the opacity of character ids. What stands: every other id is opaque, made by the core, compared only for
equality.

Amended 2026-12-19 with the owner's agreement (Taiga #1113), wording only: the kernel's runs became step chunks, and
a character id's run its id series (D3135).

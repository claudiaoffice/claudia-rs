---
id: D3042
title: "A refused step is delivered but not applied, on every replica including its author's"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel: ids, steps and the causal buffer (#1009)"
supersedes: []
superseded-by: []
---

# D3042 · A refused step is delivered but not applied, on every replica including its author's

A step the rights check (D3038) refuses is **delivered** like any other: it is in the history, the version vector and
the heads, it moves the Lamport clock, it is passed on, and steps that follow it are delivered and applied. It is only
not **applied**. The check runs wherever a step enters a history: when it is made, when it is received and when a
history is replayed. Each of the three is given the check as a parameter, not kept in the history.

**Notes.** Refused steps left out of the version vector would be offered again by every peer forever, and steps after
them would wait forever. Checking a step its own device made is needed for D3038's "the same on every replica": the
property test of #1009 found that otherwise the author applies a step all the others refuse. A parameter rather than a
field keeps `History` to one type parameter, and M9's check needs state (who was a member at the step's causal past)
that lives outside the history; if passing it gets awkward, keeping it in the history is the fallback.

Superseded in part, 2026-12-26, by D3196 and D3197: this holds only for steps truly signed by their opening, a false one
isn't delivered; and for steps that follow a refused one, what it inserted counts as inserted and deleted at once. The
rest stands.

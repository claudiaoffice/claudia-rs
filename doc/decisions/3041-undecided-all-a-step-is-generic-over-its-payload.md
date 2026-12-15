---
id: D3041
title: "A step is generic over its payload; the replication layer reads only its span"
status: undecided
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel: ids, steps and the causal buffer (#1009)"
supersedes: []
superseded-by: []
---

# D3041 · A step is generic over its payload; the replication layer reads only its span

`Step<P>` carries its id (its first `Dot`), its author, its time for people, its parents, its Lamport timestamp and a
payload `P`: the command and the command lowered into merge primitives (D3022). The replication layer asks the payload
one thing, through the trait `Payload`: how many dots the step uses (its span, at least 1). The step uses its id and
the dots after it, up to its last dot. The author is a field of the step, not of the payload, so that the rights check
(D3038) and undo per user and device (D3031) can read it without reading a command. The time is whole seconds of UTC
since 1970.

**Notes.** #1010 and #1011 bring the primitives; until then the tests use a toy payload that is only its span, as the
Python kernel's toy model did. Rejected: a concrete enum of primitives that is empty until #1010 (no step could have a
span), and a span stored beside the payload (it could disagree with it). Second opinion (Fable) agreed. Whether the
payload type stays a parameter once the primitives exist, or becomes a concrete type with the command opaque, is for
#1010 to decide.

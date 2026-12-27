---
id: D3207
title: "Others wrote while a device was apart if a step from another device came after it went apart"
status: undecided
applies-to: all
date: 2026-12-27
round: "E18.14 Devices find each other, documents can be shared: who opens a document (Taiga #1204, #1215)"
supersedes: []
superseded-by: []
---

# D3207 · Others wrote while a device was apart if a step from another device came after it went apart

When devices meet that were apart, each decides whether both wrote (D3120, Q3): then each stays on its branch, and is told of the
other's (D3180). What follows from the decision stays as the owner agreed. This changes only how a device knows it.

**Before:** by the two first haves of the connection, each of which held a step the other lacked.

**Now:** a device that goes apart keeps the last step it had (`after` in the user's place).

- *The others wrote* if a step made on another device came after that one and was here, or at the other end, when they met.
- *Somebody wrote here* if the offline branch had started by then, or the other end lacked something.

What is typed between connecting and being caught up doesn't count, as before.

**While the document is locked** nothing is decided. The user who signs in decides, as the devices met before them. For a document that was
never apart (D3226) and one that came as a file (D3228), what the first meeting showed is kept in `met.toml` until then.

**Notes.** *Example.* Yesterday Ana and Ben both wrote offline. Today Ana starts claudia; the laptops exchange everything within a second,
and she quits without signing in. Tomorrow both have the same steps, so by the first haves nobody wrote, and claudia would merge Ana's
branch into main without a word. Since a device is connected before anybody can sign in, this would be the usual case, not a rare one.
*Limit:* if the file is replaced by another device's copy while Ana is apart, steps can stand before the one she kept, and then her
branch is merged instead of kept; no words are lost. Second opinion: Fable, who wanted one rule for both cases.

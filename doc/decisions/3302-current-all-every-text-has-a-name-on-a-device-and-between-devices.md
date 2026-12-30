---
id: D3302
title: "Every text has a name, on a device and between devices"
status: current
applies-to: all
date: 2026-12-30
round: "E18.15 Text, tables and slides on one device (Taiga #1253)"
supersedes: []
superseded-by: []
---

# D3302 · Every text has a name, on a device and between devices

1. Every text of a document has a `TextId`: the body, each text box, the notes of a slide. It stands for the kernel's key of
   the text. People never see it.
2. In protocol 4 a place in a text is `CharId | { head: TextId }`: right after a character, or at the start of a named text.
   Reads and events about a text always carry its `TextId`.
3. There is no default text. The body is named like every other, and leaving the name out never means the body.
4. The same holds between devices: in the bodies of presence and previews, a caret at the start of a text and a preview with
   nothing before it name the text.

**Notes.**

*Why.* A character says which text it is in. The start of a text has no character before it, so "at the start" is only clear
while a document has one text. Text boxes, tables and slides each bring many.

*Rejected.* (a) The body needs no name: code that forgets the name would type into the body unnoticed. (b) Names on a device
only, for now: the bodies between devices would change with the first text box.

*Follows.* The bodies between devices get format 2, which takes the place of format 1. claudia is not released, so format 1 is
not read any more. Two devices need the same format to see each other's carets and previews. Built with Taiga #1257.

Supersedes in part D3122 (`after: null`) and D3175 (format 1, and the start of a text without its name).

Agreed by the owner on 2026-12-30; points 1 to 3 already on 2026-12-19 (Taiga #1154).

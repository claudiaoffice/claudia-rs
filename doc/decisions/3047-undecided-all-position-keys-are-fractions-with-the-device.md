---
id: D3047
title: "Position keys are fractions in base 256 followed by the device and the item's number"
status: undecided
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel: registers, position keys, parents, row and column ids (#1011)"
supersedes: []
superseded-by: []
---

# D3047 · Position keys are fractions in base 256 followed by the device and the item's number

A position key (P2P design, decision 8) is a string of bytes, read as a fraction in base 256 and compared byte by
byte. `PositionKey::between(before, after, device, count)` makes, where the step is made, `count` keys between two
neighbours: the shortest digits between them, then the 8 bytes of the device id, then the item's number (4 bytes),
then the byte 0x80. A list orders its items by key, then by the item's dot, so equal keys from peers still give one
order everywhere. Keys from peers are taken as they are; any bytes sort.

**Notes.** The device and the number come after the digits so that all items one step places at one spot share a
beginning no other device's keys have: two moves made at once to the same place stand one after the other, never
interleaved. Two devices that each move single items, one step at a time, to one place at once can still interleave;
for slides, styles and stacks that is cosmetic. Keys grow by about one byte per halving plus 13. Rejected:
Kleppmann's move in an RGA list of slots, which never interleaves, but a slot belongs to one list, so a reparent and a
reorder made at once could leave an item at a slot of a list it is no longer in; fractions are valid in any list. The
kernel makes no randomness of its own, so the device id stands in for the random suffix others use. Second opinion
(Fable) preferred fractions.

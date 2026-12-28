---
id: D3228
title: "Claims that came with a file are let go at the document's first meeting"
status: current
applies-to: all
date: 2026-12-24
round: "E18.13 A document is a single file on a device (Taiga #1205, #1211)"
supersedes: []
superseded-by: []
---

# D3228 · Claims that came with a file are let go at the document's first meeting

A copy of a file made while somebody typed holds their claim, and nobody releases it on the devices that have only the copy.
While its author is apart the claim does not count (D3120), but it would refuse the merge of their branch into main, and hide it
for good once the claim is older than the longest session time (D3065).

`place.toml` gains `came_as_a_file`, set

- with `has_met` when the file came from elsewhere (D3226),
- when it went back in time (D3227),
- and when somebody put another copy in its place: `file.toml` keeps `last_lock`, the last lock entry, beside `last_step`, and one
  of the two is not the file's last any more. After a crash both may be older than the file, and say nothing.

In the last two cases `has_met` is set too when somebody else than this device's author wrote in the file: they may go on writing in
the one it was copied from (D3226). The author's own backup, put back, leaves a document that met nobody as it was.

When a connection next says caught up, before the meeting decides (D3180), the device releases every claim

- that has no release here,
- that its own first have on that connection holds: it was here before, so not one that this catch-up brought,
- and whose opening is neither its own nor present: no presence of it is kept (D3162), which comes before the catch-up.

Then `came_as_a_file` goes, and the document's claims are as any other's. A kill in between releases nothing twice. Of two
releases of one claim every device counts the same one (D3070), so all judge alike.

**Somebody whose claim was let go while they typed**, on a device not connected yet, loses no word: their session ends with its
result as a step, and their next key claims anew.

**An offline branch not started yet** starts, when the document opens again, from main as it is then. So a newer copy put in place
of one that was only read shows its newer text.

**Both are told** when both wrote (D3180), also an author whose document met no device before and who was therefore never apart:
at the document's first meeting the two first haves decide it, as they do for a device that was apart.

**Notes.** Amends D3183 (the new field, and `from`) and D3180 (who is told). *Rejected:* a list of the claims kept beside the
file, as the first have says the same; a rule by which every device passes over old claims, as devices whose clocks differ would
judge differently. *Limits:* another copy put in place while its document had unfinished typing, or before a crash is recovered,
is not told from the crash. The release of a device that met only one knowing as little as itself can count before the one the
claim's author made elsewhere (D3070); steps made between the two then no longer wait, on every device alike. Second opinion
(Fable), taken in: the device's own claim, and the newer copy. Follows `doc/notes/e18-13-architecture.md`, agreed by the owner on
2026-12-23.

Amended 2026-12-28 (Taiga issue 1247), agreed with the owner: two devices that dial each other have two connections, and the one that
is caught up first may have attached once the other had brought everything. So the first haves of that one connection alone no longer
decide:

- **Claims that came with the file** are those that were here before the first connection attached since the document opened, also
  when that connection is gone, not only before the one that is caught up.
- **That somebody else wrote too** is noted in `met.toml` (`also_wrote`) as their step comes, at a document's first meeting. It counts
  if who made the step had not seen the last step made here before the first connection attached whose other end had it. The author
  is told once a connection is caught up, or as they sign in.

What a person sees stays as decided.

Amended 2026-12-28 (Taiga issue 1248), agreed with the owner: a device that was apart no longer decides by the first haves of the
connection caught up first, but as D3182 and D3207 say since that day.

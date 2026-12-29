---
id: D3277
title: "A document's cover and the devices of its users are people records"
status: undecided
applies-to: all
date: 2026-12-29
round: "E18.9 Only the people I choose can read my document: step 4, part 1 (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3277 · A document's cover and the devices of its users are people records

**`CoverSet`** says what a document tells everybody who finds its file: title, description, keywords, which app opens it, and when it was created. The line in the clear is made from it.

- *Who:* any confirmed user who may edit. Of a cover that isn't an owner's only description and keywords count; title, app and time are the
  owner's.
- *Which counts:* each names the covers it replaces, and the one counts that no other replaces; of several, the one with the lowest id.
- *At most* 2,000 characters of description and 50 keywords, each and the title as long as a name may be.

**`DeviceNamed`** says that a user signed in on a device for the first time, with the device's id and what it receives keys with. Whoever begins an epoch seals its access key for
every device of everybody who counts, so that a locked device gets it too (D3187).

- *Who:* the user themselves; it counts once they are confirmed.
- *At most* 32 devices for each user: of more, those whose records have the lowest ids.

**Notes.** *What it means for people:* nothing yet. Changing description and keywords needs a mock first; until then both are empty. *Who sees the devices:* everybody who can read
the document can see how many devices each user has, but no names of them. *Rejected:* a cover signed for everybody to check: a
locked device doesn't know who may edit. Extends D3197 and D3205 by two kinds of record. Changes D3097: the title moves out of the creating step once the file is encrypted. Second
opinion on the design: Fable. Design agreed with the owner on 2026-12-29.

---
id: D3279
title: "A locked device checks who made a step, and a changed file is read up to the change"
status: current
applies-to: all
date: 2026-12-29
round: "E18.9 Only the people I choose can read my document: step 4, part 3 (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3279 · A locked device checks who made a step, and a changed file is read up to the change

How D3196 and D3274 are used while a document is kept, passed on and opened.

- **What is kept.** A step or lock entry is kept only if the record of its opening is here, that opening signed it, and it names the hash of the one before it. Nobody has
  to be signed in for that. What doesn't fit is passed over: it isn't passed on, takes no id, and the connection stays. What comes too early waits, as in D3265, and each of several
  under one id counts in the buffer share.
- **Whose it is** is known once somebody is signed in and the people records say so. Until then it is kept and not delivered.
- **The record comes first.** An opening's record is written right before the first thing it makes, and sent right before its first step and first lock entry. Signing in only to
  read leaves nothing in the file. A record has at most 8 KiB, a message 256 of them.
- **Catch-up goes through the file once** for each time it is asked, and then says *caught up*, whatever the other device kept.
- **A changed file.** Of each opening, what stands before the change is shown. The change and what follows is read as not here, and other devices are asked for it again. The file is first copied as it
  is, once, as `Thesis.claudia.damaged` beside it. If the document's first step is missing, signing in says that the document isn't complete yet, not that the password is wrong.
- **Junk.** While nobody is signed in, a device can bring at most 4,096 new openings, and 256 MiB of what new openings made. More is asked for as somebody signs in. A first copy has no such limit.
- **The file's first line names the document,** so that this depends on no step.

**Notes.** *Example.* Somebody edits Ana's file on a USB stick and makes the CRC right again. Ana sees her text up to there, and the rest comes from Ben's device. Without the check she would read words that Ben never
wrote. *Not covered:* what Ana wrote and never sent is only in the copy, and nobody tells her yet (`doc/open-points.md`). Two different steps that one opening signed under one id split the document;
the owner agreed to a pull request of its own for that. *Rejected:* refusing a changed file, as today: one changed byte would then cost the whole document.
Changes in part: D3087 (such a file was refused), D3163 (junk of a locked document), D3265 (what is passed over). Second opinion on the design and the code: Fable. Agreed with the owner on 2026-12-30.

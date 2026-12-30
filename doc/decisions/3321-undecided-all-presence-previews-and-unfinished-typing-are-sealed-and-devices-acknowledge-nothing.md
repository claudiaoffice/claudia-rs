---
id: D3321
title: "Presence, previews and unfinished typing are sealed, and devices acknowledge nothing"
status: undecided
applies-to: all
date: 2026-12-30
round: "E18.9 Only the people I choose can read my document: step 4, part 4 (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3321 · Presence, previews and unfinished typing are sealed, and devices acknowledge nothing

**Presence and previews** travel as D3274 says, and each brings the record of its opening along: two bytes with the record's length, the record, then the sealed bytes. So every device
can check any of them by itself. Whoever only looks is seen too, though their opening has written nothing, and signing in to read leaves nothing in the file. A device where nobody is
signed in passes on only what its opening signed.

- They are sealed with the epoch that is written with; for who can't write, with the newest that nobody can read who is out. *If there is none, nothing is said* of where somebody is.
- Their body is format 2. It has no name: the document's people say what somebody is called. The author's id in it must be that of who opened the opening, or the presence counts as none.
- Where somebody is who is out is not shown.

**Unfinished typing** is sealed with a key from its user's own key slot, as format 5 of the saved session. *If it can't be opened, it is given up* and its claim released: nobody will ever open it, as after a
new code in place of a forgotten password. One of another format stays saved, as D3095 says.

**The file `place-<user>.toml`** no longer has the names of others who wrote, only their ids.

**Devices send no acknowledgements any more.** They serve to prune locks, which stays off (D3066). They come back with it. A device still keeps its replica id.

**Notes.** *Example.* Ana's old laptop, where nobody is signed in, stands between her desktop and Ben. Ben sees her caret, and the laptop can't read where it is. *Why the record goes along each time,* and not once: it has
about 500 bytes, and a device that missed it would show nobody. The record in the file is another one, made at the first step, so that neither says anything of the other. *Rejected:* keeping records that came along in a memory of their own, with limits, as the design had it.
Changes in part: D3095, D3162, D3167, D3175.

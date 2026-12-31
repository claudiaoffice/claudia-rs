---
id: D3197
title: "People records make one list everywhere; a removal names the last steps that count"
status: current
applies-to: all
date: 2026-12-26
round: "E18.9 Only the people I choose can read my document: refinement (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3197 · People records make one list everywhere; a removal names the last steps that count

Changes to people are signed **people records**, a small history beside the steps, each naming the records it knew.
Every device takes in all of them and works out the same list. A record counts if its signer was an owner by the records
it names; an acceptance is signed by the invited, and a password change by the user.

- **Two changes to one user that didn't know of each other:** removing beats a role, and viewer beats editor.
- **Several owners.** Records can already name more than one. Version 1 refuses a record that makes, removes or lowers an
  owner, except one that replaces the recovery key (D3194). Hand-over and changes among owners come with E2.13, as a later
  version.
- **The cut-off.** A record that takes rights away, or confirms a password change (D3194), names, for each opening of
  that user, the last step, lock entry and people record that counts, by dot and hash. An opening it doesn't name counts
  from nothing. It also releases the user's open claims. If the user gets the right back, openings begun after that
  record count again.
- **Another step under the same dot.** A device that holds a step the hash doesn't fit, or one before it, drops both what
  doesn't fit and what follows, and asks for the right ones again.
- **What comes after the cut-off** is refused on every device as D3042 says: kept, never applied. Steps of others stay,
  also those made after it. For them, a refused step counts as if it had been applied and what it inserted deleted at
  once; everything else it did is dropped.
- **Judging again.** Every record that changes whether a delivered step counts (a confirmation, a void invitation, a
  removal, a role) makes each device judge the history again from the start, the invited user's own included. Lock
  entries already pruned (D3066) are not judged again.

The removed user's own device doesn't apply the removal. It says so, stops syncing the document, and the copy goes on as
it was.

**Notes.** *Example.* Ben's step 10 reaches Carol, and then Ana's removal, which knows only step 9. Carol's device takes
step 10 back out, as Ana's never had it. Without a cut-off in the record, the devices would differ for good. Without the
hash, a removed Ben could send Dave a different step 9, and Dave would keep it (Fable). Changes D3038: whether a step
was allowed depends on the step's past and on the people records here, not on the past alone. Changes D3042: a refused
step's inserted content is there as deleted, so that what Carol typed beside it has a place. That others' steps go with
the refused ones was considered and dropped, since every later step would go too (Fable; D3042). "The earlier owner
wins" was dropped: an owner removed a year ago could have used it to remove the others (Fable). Names stay in the
records for good; that changes D3098, after the owner's word of 2026-12-17 that a document keeps its users' names (Taiga
#1081). Agreed with the owner on 2026-12-26.

Extended by D3277 (2026-12-29): the cover and the devices of users are people records.

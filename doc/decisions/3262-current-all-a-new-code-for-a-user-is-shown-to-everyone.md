---
id: D3262
title: "A user who forgot their password gets a new one-time code, stays the same user, and everyone sees it"
status: current
applies-to: all
date: 2026-12-27
round: "E18.9 Only the people I choose can read my document: architecture (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3262 · A user who forgot their password gets a new one-time code, stays the same user, and everyone sees it

An owner can make a new one-time code for an editor or a viewer who is a user already. It is an invitation (D3195) that names this user
and has their role of now. Accepting it gives the user new keys under a new password. Its confirmation is also the cut-off for the old
keys, as with a password change (D3194). Until then the old password still works. If the user is removed meanwhile, the invitation is void.

The user stays the same: their id comes from their first signing key, and the history goes on naming them.

The list of people says for good that the user got a new code, from whom and when, to everyone who can see the list.

For an owner there is no such code; the recovery key is for that.

**Notes.** *Why it is shown:* Ana could use the code for Ben herself, and then write as Ben. No owner could do that before. It can't be
prevented, but it doesn't go unseen. *Rejected:* letting him come back as another user, "Ben 2", with two Bens in the history.
What he wrote on a device that hasn't reached an owner's device by the confirmation is left out, as D3194 says, and words left unfinished
in a crash can't be opened any more on that device. Adds to D3194 and D3195. Second opinion: Fable. Agreed with the owner on 2026-12-27.

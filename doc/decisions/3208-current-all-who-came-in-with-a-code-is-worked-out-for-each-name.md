---
id: D3208
title: "Who came in with a one-time code is worked out for each name, and whoever is out stays out"
status: current
applies-to: all
date: 2026-12-27
round: "E18.14 Devices find each other, documents can be shared: inviting (Taiga #1214)"
supersedes: []
superseded-by: []
---

# D3208 · Who came in with a one-time code is worked out for each name, and whoever is out stays out

Four kinds of people records (D3205) come at the end of the list:

| Record | Signed by | Says |
| --- | --- | --- |
| `Invited` | an owner | the name, the name as names are compared, the role (never owner), keys made for the invitation, its slot and the slot's locator, which invitations it replaces, and a place for a user who is there already (D3262), unused so far |
| `Accepted` | the invitation's key | the invitation, the person's own keys, id and slot, and the invitation's id signed with their own key |
| `Confirmed` | an owner | the acceptance, and the last claim or release of theirs that doesn't count (D3209) |
| `Voided` | an owner | the invitations that let nobody in |

An invitation stands until another replaces it, or it is void or confirmed. Everybody works out the same from the same records:

- A new code replaces every invitation under that name that is not replaced yet. Replaced beats any confirmation (D3195).
- One confirmed under a name is the user; everybody else who came in under it is out. Two confirmed are both out.
- With nobody confirmed, a device where an owner is signed in confirms who came in alone, and voids the invitations when several did.
- Whoever is out stays out, whatever record comes later; only a newer code lets them in, as a new user with a new id.

The slot of an invitation is dropped for good once it lets nobody in. No other slot is ever dropped but unused ones. These keep the
number of slots a multiple of 8 (D3194): their numbers go up with the slots the records ever named, so that every device has the same.
Beyond the limit on records (D3205), the first 8 acceptances of each code are still kept.

**Notes.** The signature with the person's own key keeps somebody with a code from coming in under Ana's keys, and so her id. An owner's
record builds only on records of an owner, so that nobody's junk makes it wait. *Rejected:* one invitation at a time instead of each name,
as two of Ana's devices that haven't met can each invite Ben. Second opinion: Fable. Agreed with the owner on 2026-12-27.

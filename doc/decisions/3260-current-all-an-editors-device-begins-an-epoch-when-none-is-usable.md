---
id: D3260
title: "An epoch is usable when its holders are exactly today's; when none is, the writer's device begins one"
status: current
applies-to: all
date: 2026-12-27
round: "E18.9 Only the people I choose can read my document: architecture (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3260 · An epoch is usable when its holders are exactly today's; when none is, the writer's device begins one

An epoch (D3193) is **usable** when its holders are exactly those who count by the people records known here. An invitation that
isn't confirmed counts with the invitation's keys, a password change that isn't confirmed with the old keys. Of several usable
epochs the one with the lowest id is used, as before.

When a device that wants to write knows of no usable epoch, **it begins one itself, also when its user is an editor**. It waits a
short random time first, so that not every device does. The new epoch follows all those the device knows that no other follows,
and is sealed for exactly the holders the list of people gives. In every other case only an owner's device begins an epoch.
Beginning one changes nobody's rights.

Whoever finds no working entry for themselves in an epoch gets one from an honest device that has its keys.

**Notes.** *Example.* Ana's laptop removes Ben while her desktop confirms Dave, and then both are off. Carol knows of both. One epoch
lacks Dave, the other still has Ben. Before, what she writes would have stayed on her device until Ana is back. It would also have
needed a way through a crash, as the opening's key is only in memory (D3196).

*The price, accepted by the owner:* nobody can check whom an epoch's entries are for. So an editor with a changed claudia could keep
someone from reading what is new, and their locked devices from getting it, again and again until an owner removes that editor.

"Holders are exactly today's" replaces D3193's "holders all still count", which would have left Dave out. Supersedes D3193 in part.
Second opinion: Fable, twice. Agreed with the owner on 2026-12-27.

Extended, 2026-12-28, by D3264: an epoch that only lacks somebody is shared with them, also by an editor's device, instead of a new one.

Changed in part by D3276 (2026-12-29): who came in and isn't confirmed yet may write with an epoch that only lacks somebody.
Changed in part by D3360 (2026-12-30): an invitation says itself which epochs its code opens.

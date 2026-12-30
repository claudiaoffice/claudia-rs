---
id: D3264
title: "Whom an epoch is sealed for follows from the people records it builds on; one that only lacks somebody is shared"
status: current
applies-to: all
date: 2026-12-28
round: "E18.9 Only the people I choose can read my document: epochs (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3264 · Whom an epoch is sealed for follows from the people records it builds on; one that only lacks somebody is shared

Nobody can see whom the entries of an epoch are for (D3260). So two kinds of people records say it, each apart from the change of the
people that made it necessary:

- **`EpochBegun`** names the epochs this one follows, and the hashes of its keys. The epoch is named by this record's id.
- **`EpochShared`** names an epoch whose keys were sealed for those who lacked them.

Neither lists people. An epoch's **key holders** are those who count by the records these two build on: every confirmed user, by
their own keys, and every invitation that lets somebody in, by its keys. Both kinds build on the newest records of the owner, and
count if their signer was a confirmed owner or editor by these.

**What a device does that wants to write:**

1. It uses an epoch whose key holders are exactly today's, if it has the keys. Of several, one that follows another comes first, then
   the lowest id (D3193).
2. Otherwise, if of the epochs whose keys it has one follows all the others, and that one only lacks somebody, it seals its keys for
   them and uses it, also an editor's device. If several were begun at once, step 4 joins them, so that who is new can read all of them.
3. Otherwise, if there is a usable epoch whose keys it lacks, it asks for them. If nobody gives them in time, it goes on with 4.
4. Otherwise it begins one, for everybody who counts today (D3260). It follows all epochs whose keys the device has and that no other of
   them follows.

**What makes this safe:**

- *Whoever has an epoch's keys also has those of the epochs it follows.* So one whose people are right again is not used if the
  keys of a later one were given to somebody who doesn't count today.
- *Somebody who is out* can go on signing records that build on what was before. Such a record can't share, or follow, an epoch begun by
  records that came later.
- *Whoever came in and isn't confirmed yet* begins and shares none. They write with an epoch that is usable; if there is none, what they
  write stays on their device until there is.
- *If a user's own record isn't here yet*, nothing is begun or used until it comes, as their keys aren't known. Once they are out it holds
  nobody up, but the epochs they may have keys of are not used.

**An epoch begun apart** can come to light after somebody new was let in, and lack them. They ask for its keys (D3260). Whoever gives keys to
anybody always says so by `EpochShared`: otherwise, once they are out, nobody would know that they can open it.

**Notes.** *Example.* Carol may edit, then only look, and then edit again. The epoch from the beginning has the right people once more. But
Ben, who came in between and is out, got a later one, and with it the keys of the first.

*Why sharing:* a new invitation or a wider role takes nothing from anybody, so no new epoch is needed. *Why the device's own keys matter:*
an editor with a changed claudia could begin an epoch with entries that open for nobody; were it "the" epoch for everybody, all would wait.
*Rejected:* a list of the key holders in the record, which could say anything and is no better checked; and the change and its epoch in
one record, which an editor's device could not make. Adds to D3193 and D3260, which let an editor's device begin an epoch but say
nothing of sharing. Second opinion: Fable. Agreed with the owner on 2026-12-28.

Changed in part by D3276 (2026-12-29): nobody asks for keys, as they are given unasked; and what somebody unconfirmed may write with.
Changed in part by D3320 (2026-12-30): an invitation gets its first keys from its own record, without an `EpochShared`.

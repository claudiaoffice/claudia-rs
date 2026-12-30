---
id: D3320
title: "A record that gives keys can be read by everybody who gets them, and only what is final is dropped for good"
status: current
applies-to: all
date: 2026-12-30
round: "E18.9 Only the people I choose can read my document: step 4, part 4 (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3320 · A record that gives keys can be read by everybody who gets them, and only what is final is dropped for good

**For whom a record is sealed.** A record that begins or shares an epoch is sealed as D3275 says, and besides for one epoch that each person who gets the keys can read already. Who came in with a code can read what the code reads.

**What a code opens is said by its invitation:** `Invited` names the epochs, each with the line that holds the code's entry. So an invitation needs no `EpochShared` of its own. `Accepted` names the lines with the entries of whoever came in. Both records are version 3.

**A key slot** also holds the invitation's key pair to receive with, and is 289 bytes long.

**Dropped for good** is only what no later record can make right. Beside what D3275 says of people records, these are:

- an opening whose record doesn't open with all four keys of its epoch, checked against their hashes;
- one whose record names as its epoch a people record that is here, opens, and begins none;
- one that its user didn't sign, once every people record it names is here.

*Not dropped:* an opening whose user isn't in the records yet, as their acceptance may still be on its way; and epochs that nobody uses, as a device that is offline may use one. Who has fewer than all four keys drops no opening.

**Notes.** *Example.* Ana's laptop invites Ben while her desktop, not knowing, confirms Dave and begins an epoch for that. The two meet, and Ana's claudia gives Ben's code the keys of the new epoch. The record that says so was sealed with these same keys, so Ben couldn't read it.
By the records he had them, and nobody would have given them again: he would have read nothing new for good. *Found by* Fable in its review of the plan for part 4 (`doc/notes/e18-9-switch.md`), and shown by a test; a property with two devices acting apart checks it now.
*Rejected:* that whoever lacks keys asks for them, as they can't know that they lack them (D3276). Changes in part: D3201 (the length of a slot), D3275 (for which epochs a record is sealed, what is dropped), D3260 and D3264 (an invitation gets its first keys from its own record).

Agreed with the owner on 2026-12-30.

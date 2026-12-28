---
id: D3182
title: "Two devices that meet again decide on the two first haves of the connection"
status: current
applies-to: all
date: 2026-12-20
round: "E18.9 Offline and back, for the first P2P cut (Taiga #1063)"
supersedes: []
superseded-by: []
---

# D3182 · Two devices that meet again decide on the two first haves of the connection

Each end keeps the two first `have`s of a connection (D3162): what each device held when they met. When the other's
`caught up` arrives on the first connection to catch up after the device was apart, the document host:

1. ends any live session on its offline branch (D3120), so that its result does not land after a merge;
2. decides on the two first haves: both wrote when each holds a step the other lacks;
3. if not both wrote, merges its offline branch, if it has one, into main (D3027, D3180), including what it typed between
   reconnecting and `caught up`, and goes back to main, claiming again; the merge waits while a claim on main touches what
   it brings in (D3065), and is made again after each command, so at that claim's release;
4. if both wrote, stays on its branch, unmerged (D3180), claiming again on it (D3061), and tells its windows that the
   other also wrote, naming the other's branch: the branch of the first step the other's first have holds and this one's
   lacks that is not on main, or main when all are (D3184).

A device apart on a branch kept after "both wrote" stays on it and decides nothing at the next meeting (D3183).

**Notes.** The owner's answer to the design skeleton's Q3, 2026-12-18 ("Agreed, option (a)"). Deciding at the other's
`caught up` on the history then lets the two ends decide at different moments on different histories: in "Ana types at
once when the connection is back", Ben would merge "!" while Ana's " red" kept her on a branch without it. On the two
first haves both reach the same verdict, whichever `caught up` comes first; the skeleton's §2.6 table walks the four
scenarios. Limit: with three devices each connection has its own first haves; #1064 tests that. Rejected: deciding at
`caught up` with a reconnecting device typing on main, which narrows the race but does not remove it. Amends D3120's
test for "both wrote" (its "Offline branches" list), which stands otherwise. Taiga #1063.

Superseded in part, 2026-12-27, by D3207: point 2 is gone, that both wrote when each of the two first haves holds a step the other lacks. A
device now keeps the last step it had as it went apart, and others wrote if a step of another device came after it. So the branch
named in point 4 is that of the first of those steps. When the meeting comes while the document is locked, the user who signs in
decides it. What stands: the rest.

Amended 2026-12-28 (Taiga issue 1248), agreed with the owner: two devices that dial each other may have two connections, and what is
decided must not depend on which is caught up first. So a meeting is with a device, not over a connection:

- The meeting is judged by the two first haves of the **first connection to that device**, whichever of its connections is caught up
  first. What is typed once that one is there does not count as written apart, at either end.
- A connection belongs to the same meeting while another one to the device is attached, or when it is kept in that one's place
  (D3161), whose end may reach the document first. When a connection broke and none took its place, the next one begins a new
  meeting: what was typed since counts as written apart, so the branch is kept and nothing is mixed unasked.
- For this a connection tells its document host, as it attaches, which device it leads to. That is kept in memory only: it is not
  stored, not logged, and nothing new goes between devices.
- When a user signs in and several devices are caught up, both wrote if that is so with any of them.

*Example.* Only Ben wrote apart. Both laptops dial, and Ana types between the two connections. Before, her words and his each stayed on
a branch when the second connection was caught up first. Ben's device could not tell this from a first connection to Cleo, who has
nothing new, while Ana did write apart.

*Limits*, in which no words are lost:

- When one end sees the first connection break and the other sees it replaced, the two may still judge differently: one keeps a branch
  that could have been merged.
- For a user who is signed in, the first device to be caught up decides. If that is Cleo, who has nothing new, Ana's branch goes into
  main although Ben, who is still catching up, wrote too.

Second opinion: Fable.

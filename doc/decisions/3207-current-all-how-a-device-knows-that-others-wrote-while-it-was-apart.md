---
id: D3207
title: "Others wrote while a device was apart if a step from another device came after it went apart"
status: current
applies-to: all
date: 2026-12-27
round: "E18.14 Devices find each other, documents can be shared: who opens a document (Taiga #1204, #1215)"
supersedes: []
superseded-by: []
---

# D3207 · Others wrote while a device was apart if a step from another device came after it went apart

When devices meet that were apart, each decides whether both wrote (D3120, Q3): then each stays on its branch, and is told of the
other's (D3180). What follows from the decision stays as the owner agreed. This changes only how a device knows it.

**Before:** by the two first haves of the connection, each of which held a step the other lacked.

**Now:** a device that goes apart keeps the last step it had (`after` in the user's place).

- *The others wrote* if a step made on another device came after that one and was here, or at the other end, when they met.
- *Somebody wrote here* if the offline branch had started by then, or the other end lacked something.

What is typed between connecting and being caught up doesn't count, as before.

**While the document is locked** nothing is decided. The user who signs in decides, as the devices met before them. For a document that was
never apart (D3226) and one that came as a file (D3228), what the first meeting showed is kept in `met.toml` until then.

**What happens in these cases**, each with a test in `crates/claudia-server/tests/offline/who_else_wrote.rs`:

| Case | What happens |
| --- | --- |
| claudia is killed as Ana begins to write apart | The last step is on the disk before the first one made apart, and a kill between that step and the note that the branch started changes nothing: her branch is found again, and the next meeting decides as without the kill |
| What came was written by Ana herself, on her desktop | It counts as another device's, as D3180 and D3182 say today: each device stays on its branch, and the note says "You also wrote on another device" |
| Ana starts and quits several times without signing in, and meets Ben, then Cleo | Whichever of the two wrote, her branch is kept, and she is told as she signs in. If both wrote, she is told of the one whose step came first; today it is the one met first |
| Nobody else wrote | Her branch goes into main without a note, as today |
| Ana wrote only in the second before her device counted itself apart, so on main, and Ben wrote apart | If she is signed in when they meet, she is told of his branch, as today. If they met in a start without her, she isn't told: by then he has all she wrote. Both keep their texts and nothing is merged |

**The note to oneself.** Who wrote on another device of their own reads "You also wrote on another device while you were apart, merging
that work from its branch into yours becomes possible later" instead of their own name (the owner, 2026-12-27). The window knows it by
the name, which is one user's in a document.

**Notes.** *Example.* Yesterday Ana and Ben both wrote offline. Today Ana starts claudia; the laptops exchange everything within a second,
and she quits without signing in. Tomorrow both have the same steps, so by the first haves nobody wrote, and claudia would merge Ana's
branch into main without a word. Since a device is connected before anybody can sign in, this would be the usual case, not a rare one.
*Limit:* if the file is replaced by another device's copy while Ana is apart, steps can stand before the one she kept, and then her
branch is merged instead of kept; no words are lost. Second opinion: Fable, who wanted one rule for both cases.
Agreed with the owner on 2026-12-27, the last case of the table too. Supersedes D3182 in part (how both sides know that both wrote) and
amends D3120, whose test for "both wrote" D3182 had replaced; the rest of both stands.

Amended 2026-12-28 (Taiga issue 1248), agreed with the owner: *Somebody wrote here* also if a step of another device on a branch of
its own came while the user was signed in and the device apart, and who made it had not seen the last step made here on main as the
devices met. The branch and its author are kept at once in the user's place (`also_wrote`, beside `after`), until the devices have
met. Without it, a connection that takes Ana's words from the second before she counted as apart to Ben, and then goes, would hide
his branch from her: by the next one's first haves he lacks nothing. The same if claudia restarts in between. "When they met" is as
the first connection to that device attached (D3182).

The table stands, its last row too: **if the devices met in a start in which Ana never signed in, she is not told**, as nothing is kept
while the document is locked.

Amended 2026-12-30 (Taiga task 1239), agreed with the owner: *who only changed the page has not written,* neither here nor on another
device. A step that only sets the page (D3287) counts nowhere in this decision, nor in what D3226 and D3218 decide in the same way. What
happens then:

| While they were apart | When they meet |
| --- | --- |
| Ana only changed the paper, Cem wrote | Cem's words go into everybody's text by themselves, and both have Ana's paper |
| Ana changed the paper and wrote, Cem wrote | Both wrote: each stays on their branch, as before |
| Both only changed the page | One of the two pages is everybody's, and no branch is left |

The history shows each change of the page all the same. A step that sets the page and does anything else is writing. What a changed claudia
sets as a page and is none (D3288) is no writing either. The page is the only value for which this holds. Another value of the whole
document can join it if it is read from main wherever people work, as the page is: two that were set apart then end as one by themselves,
and there are no two texts to keep apart. The rule is `is_writing`, in one place that all of these ask. The table above stands.

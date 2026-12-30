---
id: D3287
title: "The page is one value of the document, on main, wherever its people work"
status: undecided
applies-to: all
date: 2026-12-30
round: "E18.10 Import, export, printing: slice L (Taiga #1239)"
supersedes: []
superseded-by: []
---

# D3287 · The page is one value of the document, on main, wherever its people work

**What a person sees.** Ana and Cem are not connected. Ana chooses A5, Cem Letter. Once they are connected again, both have the same
paper, A5 or Letter, also when both wrote meanwhile and their texts stay apart. The history of both says who changed the page.

1. Paper, orientation, margins and page numbers are one register of the document, `page` (D3037): two pages chosen at once never end as half
   of each.
2. **It is always read from main and changed on main,** also while a device is apart, and by somebody who stays on a branch of their own since
   both wrote (D3207). What is typed goes on their branch as before.
3. The history shows a change of the page to everybody, on whichever branch they are.
4. The document keeps no name of the paper. Its size says which it is, and the window finds the name. A name and a size could contradict
   each other.
5. The value is JSON, as for what an import lost (D3247). A later version may add fields, which this one passes over.

**Notes.** *Why main.* On the branches they work on, Ana and Cem would each keep their own page for good, as such branches are not merged by
themselves. The agreed scenario says otherwise.

*Rejected.* (a) A register each for paper, margins and orientation: Ana's small paper and Cem's wide margins could leave no room. (b) The paper's
name beside its size, as protocol 3 has it.

*Cost.* Of a new paper and page numbers chosen at the same moment, one is lost, and nobody is told yet. An older claudia that changes the page
drops what a newer one added to it. Undo, once built, has to look for a change of the page on main.

*Open for the owner.* A page changed apart counts as having written apart (D3207). So Cem's words stay on a branch of their own when Ana
only changed the paper meanwhile. That is not changed here, as D3207 is agreed; `doc/open-points.md` has it, to be settled before people can change
the page.

Second opinion (Fable): the same on main, one register, JSON and the name; it would change the rule of D3207.

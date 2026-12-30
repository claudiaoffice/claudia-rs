---
id: D3288
title: "A page that can't be printed is refused where it is chosen, and one that comes all the same reads as the default page"
status: current
applies-to: all
date: 2026-12-30
round: "E18.10 Import, export, printing: slice L (Taiga #1239)"
supersedes: []
superseded-by: []
---

# D3288 · A page that can't be printed is refused where it is chosen, and one that comes all the same reads as the default page

1. A side of the paper is 25 to 1200 mm long. The margins leave at least 10 mm across and down, whichever way the paper lies, so that turning a
   page never fails.
2. The device refuses any other page a window asks for: `paper_size` or `no_room`. The page stays as it was, and nobody's typing ends.
3. A changed claudia can still send a step with such a page, or with something that is no page. **Every device takes the step and reads the
   default page:** A4 upright, 2.5 cm on every side, no page numbers. Choosing any page replaces it.
4. A view for who may only look has the page (D3269). One from before views had a page reads as the default page. One with a
   page that can't be printed is no view.

**Notes.** *Another way than planned.* The plan for printing says that every device refuses such a step. Refusing takes the whole step, not only
its page. An import will set the page in the step that creates the document, so refusing that would take the text as well. And what is refused
would depend on the version of claudia. As decided here the page depends on the steps alone, so all devices agree.

*What it costs.* The page from before is not kept: who sends such a step sets the page back to A4. They could do so with a sound page too.

*Rejected.* Taking the best of several pages chosen at once when the winning one is none: it helps in one rare case only.

Second opinion (Fable): the same.
Agreed by the owner on 2026-12-30.

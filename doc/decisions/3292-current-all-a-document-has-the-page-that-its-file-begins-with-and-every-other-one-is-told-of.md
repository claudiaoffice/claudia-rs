---
id: D3292
title: "A document has the page that its file begins with, and whatever else its pages have is told of"
status: current
applies-to: all
date: 2026-12-30
round: "E18.10 Import, export, printing: slice N (Taiga #1239)"
supersedes: []
superseded-by: []
---

# D3292 · A document has the page that its file begins with, and whatever else its pages have is told of

**What a person sees.** Ben's report begins on Letter paper and has one wide page for a table. Ana reads before she imports it that all pages will
be alike, as the first one is. Her document is on Letter paper.

1. **The first page counts:** in a Word file that of the first section, in an OpenDocument text the kind of page that the first paragraph or table
   names, or else `Standard`. If a later page has another paper, orientation or margins, that is a loss: *pages of several kinds*. So are
   margins that mirror each other on left and right pages, unless both are as wide. It is told of also when the text may be too short for the second kind.
2. **A page that no document can have** (D3288) becomes the default one, and that is a loss: *the page*. It is one with a paper or margins
   beyond the limits, or with something that is no length. Page numbers stay on.
3. **What a file leaves out is as on the default page,** and nobody is told: nobody chose it.
4. **Rounding is taken back.** A paper less than 0.2 mm from one of the window's list is exactly that. Any other length less than 0.035 mm from a
   tenth of a millimetre is that tenth. Word counts in twentieths of a point and LibreOffice in hundredths of a millimetre, and without this an
   A4 would come back as 210.01 mm.
5. **A margin reaches to the text,** as in a Word file. In OpenDocument the room beside a border, a header and a footer stand between the margin and
   the text, so they are added.
6. **Extra room for the binding, columns and borders** are told of as the layout of the pages. The room for the binding is no part of the margin. LibreOffice
   counts it into the left one of an OpenDocument text, and it is taken out there.
7. An export says all of the page, also of one that nobody changed.

**What changes in D3252 and D3283.** Pages wider than high are no loss any more, and margins are no longer "how all of the text looks when nobody says
more". Two new kinds of loss, `various-pages` and `unusable-page`, stand beside `page-layout`, each one line without a count.

**Notes.** Rejected: one kind for all three with another sentence for each, as the device tells kinds and never sentences (D3242), and codes can be split
later but never joined. Rejected: the page that most of the text is on, which nobody could check at a glance.

Second opinion (Fable): the same, but would add the room for the binding to the margin, which keeps the lines of the text as they were. Not done,
as claudia then says that the room is gone while it is there, and on one side of every page.

Agreed by the owner on 2026-12-30.

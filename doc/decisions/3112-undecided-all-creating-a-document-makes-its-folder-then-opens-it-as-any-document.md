---
id: D3112
title: "Creating a document makes its folder, opens it as any document opens, then makes the creating step"
status: undecided
applies-to: all
date: 2026-12-19
round: "E18.2 Server shell: create and open a document (#1046)"
supersedes: []
superseded-by: []
---

# D3112 · Creating a document makes its folder, opens it as any document opens, then makes the creating step

A window asks to create a document (the design skeleton, §2.8); `Documents::create` does it in four steps:

1. `documents` draws the opening id that will make the creating step. The creating step's dot is that opening's first,
   `(opening, 1)`, so the document's id (D3110) is known before anything is made.
2. A document host starts for that id. In it, the document's folder is made with an exclusive create, which fails if
   the folder exists, so that no document is ever made in another's folder; the author id is drawn and written before
   the store is first made (D3086).
3. The document host opens the folder as every document host opens one (D3090): its opening on the list, the store,
   the replica, an empty one here. It then makes the creating step (D3111).
4. The window that asked is attached as to any document. The document host stays open until the program stops
   (D3091).

If anything fails after the folder was made, the folder is removed again, so that no folder is left without a
document; a folder the call did not make is never touched. The document is then refused, with the reason, until the
program restarts (D3093).

**Opening checks the name.** When a document's file holds a creating step whose dot is not the id its folder is named
after, opening refuses it (`Error::OtherDocument`), and its opening comes off the list again. A folder copied or
renamed must not serve one document under another's id, which peers ask for it by (D3161). A file with no creating
step yet passes.

**Notes.** *Rejected: making the document in a temporary folder and renaming it into place*: `Documents` takes stores
other than files (memory stores in the tests), and Windows does not rename a folder whose file is open. The price is
that a crash between the store's first line and the creating step leaves a folder whose file holds no step and whose
id no window was told. Such a folder can be recognised: its file is empty and its own opening, the one of its id, is
on its list of openings not closed cleanly. A first replica that crashed (Taiga #1062) leaves an empty file too, but
with an opening that is not the id's, and must not be swept. Sweeping is left for later (a Taiga item).

Two drawings of one opening id would need 64 random bits to meet; the second document host would then fail at the
exclusive create rather than mix two documents (D3074). Second opinion (Fable): agreed on in-place creation, on
attaching through the same path as an existing document, so that a document host started again after a panic opens
the document rather than creating it twice, and on the check of the name; it proposed the sweep rule above. Taiga
#1046.

---
id: D3258
title: "An export has the text as its window shows it when Export is pressed, others' typing included"
status: current
applies-to: composes
date: 2026-12-28
round: "E18.10 Import, export, printing: slice G (Taiga #1235)"
supersedes: []
superseded-by: []
---

# D3258 · An export has the text as its window shows it when Export is pressed, others' typing included

**What a person sees.** Ana reads "Hurry! Meet me at noon." in her window, where Cem is just typing "Hurry! ". She exports, and that is what
Ben reads. Her own words are in the file as well, also those that wait for Cem to let go of a place. What another branch has isn't.

- **It is the text at Export, not at Save.** What anybody types while Ana reads what the file can't hold is not in it.
  One exception: a file that claudia has forgotten is made again at Save, with the text of that moment (D3259).
- **Others' typing is laid over the text as the web draws it** (D3133): in place of the words it replaces, up to the end of their
  paragraph. Where two people type in one place before that is decided, both are in the file, as both are on the screen. Once the
  finished words are here, their preview goes, though the lock is not released yet: nothing is there twice.
- **Asking changes nothing.** Ana's lock session goes on, no step is made, and the history has no line of it.
- **Whoever is shown the text can export it:** who may only look, and who is out of the document but may still copy their text (D3195). They
  get what their window shows and nothing else.

**Notes.** The file can so have words that Cem deletes a second later, and that no version of the document ever has. That follows from
the agreed scenario "Cem is typing in the same text". *Rejected:* ending the lock session first, as `paragraphs` does. It would make a step
in the history just because somebody exports. *Rejected:* taking the text as it is at Save. The list of losses Ana agreed to might not
fit it any more.

Somebody who is out could copy the text by hand anyway, so refusing the export would protect nothing.

Second opinion (Fable): the same on the lock session, on the previews and on who is out.

Agreed by the owner on 2026-12-28.

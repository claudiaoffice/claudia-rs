---
id: D3114
title: "A window's URL refuses a document id typed in capitals, as everything else refuses a string that is not an id"
status: current
applies-to: all
date: 2026-12-19
round: "E18.2 Server shell: create and open a document (#1046)"
supersedes: []
superseded-by: []
---

# D3114 · A window's URL refuses a document id typed in capitals, as everything else refuses a string that is not an id

A document id has one string (D3110), and the program refuses every other. That holds at the window's URL too: an id
typed or pasted into a browser in capitals is not an id, and the window is refused as for any document not found.
Nothing turns another string into an id: not the window's URL, not the folders, not the hello between devices (D3161),
not the debug route.

**Notes.** The question put to the owner for D3110 described this edge; the owner chose the id's form, and this rule
was written apart so that it is agreed on its own. Taiga #1046 proposed that the window's URL, the one place where a
person writes an id, lowercase what it is given and send the browser on to the canonical URL (Fable's advice). The
owner, 2026-12-19 (decisions review): "be strict - refuse capitals at the URL." Nothing had built the lowercasing, so
no code changes: the program's id parser already refuses capitals.

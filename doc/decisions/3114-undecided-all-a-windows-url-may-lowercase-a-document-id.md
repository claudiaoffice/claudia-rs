---
id: D3114
title: "A window's URL may lowercase a document id typed in capitals, and nothing else turns another string into an id"
status: undecided
applies-to: all
date: 2026-12-19
round: "E18.2 Server shell: create and open a document (#1046)"
supersedes: []
superseded-by: []
---

# D3114 · A window's URL may lowercase a document id typed in capitals, and nothing else turns another string into an id

A document id has one string (D3110), and the program refuses every other. A person may still type or paste one into
a browser in capitals. The window's URL, the one place where a person writes an id, may lowercase what it is given
before it becomes an id, and send the browser on to the canonical URL, so that the address shown is the id's one
form. Nothing else turns another string into an id: not the folders, not the hello between devices (D3161), not the
debug route.

**Notes.** It is for the window's tasks to build (Taiga #1042, #1048). The question put to the owner for D3110
described this edge; the owner chose the id's form, and this rule is written apart so that it is agreed on its own.
Lowercasing at the edge costs a typed URL nothing, and keeps a second folder from ever existing. Second opinion
(Fable): lowercase only at the human input edge, before it becomes an id, and redirect to the canonical URL. Taiga
#1046.

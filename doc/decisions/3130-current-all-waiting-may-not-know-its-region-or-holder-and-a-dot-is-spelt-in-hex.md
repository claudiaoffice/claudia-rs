---
id: D3130
title: "A step or branch id is its dot in hexadecimal; waiting may not know its region or its holder"
status: current
applies-to: all
date: 2026-12-19
round: "E18.3 composes: text, text methods and events (#1053)"
supersedes: []
superseded-by: []
---

# D3130 · A step or branch id is its dot in hexadecimal; waiting may not know its region or its holder

**Ids.** Protocol 4's `StepId` and `BranchId` (opaque strings, D3007) are a dot written as D3110 writes one: its
opening in 16 lowercase hexadecimal digits, `-`, and its counter in lowercase hexadecimal without leading zeros, as
`3f9a0c1d2e4b5a69-1e`. One writer makes that string for a document's id and for these (`DotText`), so a dot has one
string. A branch is named by the dot that names it in the kernel (D3055): main by the document's creating step, whose
string is then the document's id, an offline branch by its first step. A character id's series is the same 16 digits
(`window::host_to_protocol`), its counter a number, as `CharId` is a pair (D3013).

**`waiting`.** Its `region` and `held_by` may be null: the device knows the winner's claim but not, in the first P2P
cut, its holder's name, which comes with their presence (Taiga #1061), nor yet the words in the window's text order
(Taiga #1047). A client draws the waiting mark on the step's words either way.

**`offline_branch` about the other's branch** (the design skeleton's Q7): `kind: 'offline'`, `label` their name or
"another device", `active: false`, and `forked_from` and `head` null, as the device knows neither: a branch starts
from a set of heads, and its head moves at the other's next step.

**Notes.** *Rejected for waiting:* a placeholder name in `held_by`, which would put a person in the document's list who
is not one. Filling `region` from the claim's held ranges as one character range from the first to the last would be
the claim's span, wrong where its ranges are not side by side in the text (D3136); a list of regions, as presence
has, is #1047's to build. *Rejected for ids:* `<16 hex>:<decimal counter>`, a second string for a dot beside D3110's
(the coordinator's finding); a document id and a step id are told apart by where they stand, not by their form. The
counter through 32 bits, as character ids carry it, which could make two ids one; a literal `"main"`, which would give
main two spellings. *Open:* in "Ana killed; Ben types in her words"
(skeleton §2.6, last row), the other's branch is main; whether Ben's note then says `kind: 'main'` is #1063's. Second
opinion (Fable): all three, as written here. Asked by #1042. Taiga #1053.

Agreed with the owner on 2026-12-19 (Taiga #1053).

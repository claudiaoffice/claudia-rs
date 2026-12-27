---
id: D3261
title: "An editor who may only look from now on keeps the steps in their file, unseen"
status: current
applies-to: all
date: 2026-12-27
round: "E18.9 Only the people I choose can read my document: architecture (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3261 · An editor who may only look from now on keeps the steps in their file, unseen

When an editor becomes a viewer, the steps already in the file on their device stay there. claudia no longer shows the history or the
chat, adds no steps, and shows the view (D3198) like any viewer's device.

If something the user wrote comes after the cut-off (D3197), claudia tells them and lets them copy the text. Then the device judges the
history by the cut-off at once, not only when the user may edit again. Otherwise it would later show words that nobody else has.

When the user becomes an editor again, the device fetches only the steps it lacks, and asks anew for any that don't fit (D3197, "another
step under the same dot").

**Notes.** They have had the history already, and keep the keys of the epochs until then; what comes later is sealed with keys they
don't get. *Rejected:* making the file anew without the steps, which takes nothing from them that they couldn't have copied, and could
lose words that reached nobody. A viewer who was never an editor has no steps, as D3198 says. Supersedes D3198 in part. Second opinion:
Fable. Agreed with the owner on 2026-12-27.

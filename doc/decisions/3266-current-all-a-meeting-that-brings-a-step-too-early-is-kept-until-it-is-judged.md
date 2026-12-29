---
id: D3266
title: "A meeting that brings a step too early is kept beside the document until that step is judged"
status: current
applies-to: all
date: 2026-12-29
round: "E18.9 Only the people I choose can read my document: the keeper (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3266 · A meeting that brings a step too early is kept beside the document until that step is judged

Whether somebody wrote beside us is judged as a step is delivered, by the first *haves* of the meeting that brought it (D3226, D3207). A
kept step may be delivered much later (D3265). A later meeting says nothing of it, as it was here when that one began.

So `met.toml` gets a list, `unjudged`. Before a step is kept that can't be delivered yet, the meeting that brings it is written there:

| Field | What |
| --- | --- |
| `kept_before` | How many steps the file held as the meeting began |
| `theirs` | The last step the other device had of each opening it brought something of, and of each made here |
| `first` | Whether the document had met no other device before |
| `alone`, `typed_unseen` | How it stood then (D3218) |

A meeting going on is asked first, then this list. It is emptied once every step is delivered and no connection is attached. It holds 32
meetings at most, the oldest going first, as a dishonest device could bring such steps at every connection. A meeting with more than
1,024 such openings is not kept.

**Not covered:** somebody was apart and is back on main when the rest of such a step comes. As before, they are not told of it.

**Notes.** *Example.* Ben wrote in a copy of Ana's file. Carol's device has only the end of what he wrote, and passes it on. Later his own
brings the beginning. Without the list, Ana would never be told of his text. Adds to D3206, D3226 and D3228. A locked document will need the
same list for all its meetings; that comes with the second half of step 2A. Second opinion: Fable. Agreed with the
owner on 2026-12-29.

Extended by D3267 (2026-12-29): while a document is locked, every meeting that brings something is kept.

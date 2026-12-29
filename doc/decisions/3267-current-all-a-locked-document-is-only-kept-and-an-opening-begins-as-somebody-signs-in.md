---
id: D3267
title: "A locked document is only kept, and an opening begins as somebody signs in"
status: current
applies-to: all
date: 2026-12-29
round: "E18.9 Only the people I choose can read my document: the keeper (Taiga #994)"
supersedes: []
superseded-by: []
---

# D3267 · A locked document is only kept, and an opening begins as somebody signs in

Until now a locked document was read all the same: it had its text in memory, with everybody's steps counting. Once steps are encrypted it
can't be. So while nobody is signed in, only its keeper (D3265) is there. It keeps and passes on, and reads nothing.

- **Signing in reads the document.** Then what came meanwhile is judged as it would have been when it came, once: who signs in next on the
  same device isn't told of it again. If the document can't be read, or who signs in is no user of it, it stays locked and goes on being kept.
- **An opening begins as somebody signs in**, not as the document opens, and ends as the document is locked. A document that is only
  passed on makes none. The opening that creates a document is the exception: it is listed as the document's folder is made (D3112).
- **Making way.** When who is signed in is out and somebody else signs in (D3195), the document is locked and unlocked for them. The
  connections stay. Until now the whole document closed and opened again. What a window of the first still asks is not answered, nor done
  in the other's name.
- **A crash while locked** is known by a mark, `open` in `openings.toml`, from when the document opens until it closes cleanly.
- **What a locked document keeps for later**, in `met.toml`:

| Field | What |
| --- | --- |
| `unjudged` | Every meeting that brought something, not only those that brought it too early (D3266). Of more than 32, the oldest goes that was not a first meeting. `kept_since` says how many steps were kept then: those before were judged as they came |
| `let_go_up_to` | How far the claims go that are to be let go: those that came with the file (D3228), and others' as the last place is removed (D3218). Which of them nobody released shows as somebody signs in |
| `together_once` | How many steps were kept as the document met another device again after its last place was removed (D3218) |

- **Presence and previews** are passed on unread. A preview goes by its age only, and each connection may have brought 64 at most.
- **The limit of 1,024 parents** (D3163) no longer refuses a step or lock entry that comes: a locked document can't count them. One with
  more is kept and passed on, and delivered nowhere. It holds up only its own opening.
- **The front page** still shows a locked document's name and when it changed. It is read for that, and what was read is dropped again.

**Not covered, as decided in D3207:** Ana wrote only in the second before her device counted itself apart, and Ben wrote apart. If the
devices met while her document was locked, she isn't told of his branch.

**Notes.** *Why no device refuses a step for its parents:* a dishonest device could give a locked one such a step. Every honest device it is
passed on to would then close the connection, again and again. *What a person notices:* nothing, but that a long document is read as they
sign in instead of before. 10,000 steps take less than 0.2 s. Changes D3074 and D3090 (when an opening begins and is listed), D3163 (the limit on parents)
and D3266 (which meetings are kept). The design is `doc/notes/e18-9-keeper.md`, agreed with the owner on 2026-12-29. Second opinion on it: Fable. Agreed with the
owner on 2026-12-29.

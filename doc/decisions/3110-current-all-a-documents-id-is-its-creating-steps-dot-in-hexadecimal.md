---
id: D3110
title: "A document's id is its creating step's dot, written as 16 hexadecimal digits, `-`, and the counter"
status: current
applies-to: all
date: 2026-12-19
round: "E18.2 Server shell: create and open a document (#1046)"
supersedes: []
superseded-by: []
---

# D3110 · A document's id is its creating step's dot, written as 16 hexadecimal digits, `-`, and the counter

*The owner, 2026-12-19 (Taiga #1046), in the session that builds it, choosing "B: hex-dash (Recommended)":* a
document's id, as its folder `<data>/documents/<id>/` (D3086) and the URLs people share write it, is the dot of its
creating step (D3055): its opening as exactly 16 lowercase hexadecimal digits, then `-`, then its counter in lowercase
hexadecimal without leading zeros, as `3f9a0c1d2e4b5a69-1`.

- **One string for each dot.** Every other string is refused, capitals, leading zeros and a counter of 0 included, so
  that a document has one folder, also on Windows and macOS, whose file systems ignore case, and is asked for by one
  name (D3161). `DocumentId` in `claudia-server` holds the dot; its `FromStr` is the one parser, `Display` the one
  writer.
- **The counter is hexadecimal too.** For a document created as #1046 creates it, it is always `1`; `-10` would be
  sixteen.

**Notes.** Supersedes D3086 in part: D3086 left `<id>`'s form to Taiga #1046; it is this one. What a window's URL
does with an id typed in capitals is D3114's, undecided. The options weighed: (A) 32 hexadecimal digits of fixed length, mostly zeros and hard to read out; (B) this
one; (C) base32 with a dash, 15 characters, but no longer the form that `author.toml`, `openings.toml` and the logs
write ids in, so an opening could not be searched for across them; (D) base64url, shortest, but case-sensitive, so
two ids could share one folder where case is ignored. A form with the opening alone when the counter is 1 was
rejected: two shapes for one length saved. Second opinion (Fable): B, for the same reasons; it added stating the
counter's radix and refusing a counter of 0 and more than 16 digits.

The id names the creator's opening id, which a peer learns from the hello anyway (D3161); as opening ids are drawn for
each document and opening (D3074), it ties the creator to nothing else. A one-digit typo is another valid id: the
window then asks peers for a document none has (Q6 of the design skeleton), which costs a few dial attempts. No check
digit was added; adding one later changes every id, folders included.

Extended, 2026-12-23, by D3220: a document's id is read from the first step of its claudia file, not from a folder's name.

Changed in part by D3278 (2026-12-29): the opening is written with 32 digits, and what has 16 is no document's id any more.

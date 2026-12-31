---
id: D3175
title: "The bodies of presence and previews between devices, format 1"
status: current
applies-to: all
date: 2026-12-20
round: "E18.9 Presence and previews between devices, for the first P2P cut (Taiga #1061)"
supersedes: []
superseded-by: []
---

# D3175 · The bodies of presence and previews between devices, format 1

D3162 puts a presence's opening and a preview's claim, and the number of each, in the clear, and the rest in a body
with a format byte of its own. Format 1 is that byte, `1`, followed by the body in `postcard`, as the frames are
(D3160):

```text
PresenceBody    { author: AuthorId, name: String, colour: String, branch: PresenceBranch, windows: Vec<PeerWindowPlace> }
PresenceBranch  = Main | Started(Dot)                      // an offline branch by the dot of its first step
PeerWindowPlace { window: u64, caret: Option<PresenceCaret>, selection: Option<(Dot, Dot)> }
PresenceCaret   = Start | After(Dot) | InPreview { claim: Dot }
PreviewBody     { after: Option<Dot>, char_range: Option<(Dot, Dot)>, text: String, caret: u32 }
```

- **Who.** The author's id, their name from the device's settings, empty when they gave none, and their colour as
  `#rrggbb`. Names and colours travel here and never in the hello (D3161).
- **Where.** Every window of the opening attached now, also one that shows no caret yet, as "Who is here" lists each
  (D3178); its caret and selection by real ids only. A caret inside the device's live session goes out as `InPreview`
  of the session's claim, since a provisional id never leaves the device (D3120); the receiver places it by that
  preview. A presence with no windows says the opening has no windows, as when it closed cleanly (D3162).
- **Branch.** Presence is shown only to those on the same branch (D3061): main, or a started offline branch by the dot
  of its first step. A device on a branch not started yet sends no presence, as nobody else can be on it.
- **Preview.** D3120's `PreviewData`: the text in place of the characters from one end of `char_range` to the other,
  right after `after`, and the typist's caret counted in Unicode scalar values (D3123).
- **Reading.** A body whose first byte is another format is kept and passed on but not shown, so that a later format
  goes through a device that cannot read it (P2P design, decision 17). Bytes that are no body of format 1 are not
  kept. A body over 64 KiB is not kept (D3163).

**Notes.** Agreed by the owner as written on 2026-12-20 (decision card in the decisions thread). It fixes what the
design skeleton's §3.5 sketched, with two changes. The caret is optional, as a window that has told no caret yet may
have a selection; and a caret at the head of the text is `Start`, as a text anchor is (D3123), rather than a text anchor
nested inside. The colour is picked by the author's id from protocol 3's three colours, as the welcome does: Taiga
#1061's comment from #1056's review asks that colours be chosen by connection, which the web's drawing decides (#1056).

Superseded in part, 2026-12-30, by D3302: format 1 gives way to format 2, in which a caret at the start of a text and a preview
with nothing before it name their text. All else stands. The code follows with Taiga #1257.

Changed in part by D3361 (2026-12-30): bodies are format 2: a presence has no name, and its author must be who opened the opening.

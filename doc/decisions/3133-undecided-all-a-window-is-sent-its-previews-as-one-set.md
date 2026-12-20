---
id: D3133
title: "A window is sent the previews it is to show as one set, each named by an id; their numbers stay on the device"
status: undecided
applies-to: all
date: 2026-12-20
round: "E18.3 composes: text, typing and preview events with their text (#1054)"
supersedes: []
superseded-by: []
---

# D3133 · A window is sent the previews it is to show as one set, each named by an id; their numbers stay on the device

Protocol 4 sends a window its previews in one event of its own, `previews { items: Preview[] }`: every preview the
window is to show now, which replaces the set it showed. A preview not among them is gone; `[]` says none is left. The
event goes when the set changes: after a keystroke of a lock session, when a session begins, and when it ends. Within
one output, a preview that went, or whose place (`after` or `char_range`) changed, is taken out before the `text` event,
and one that came or changed is sent after it, so that no preview names a character that text event deletes.
So at a release, `previews` without the session's preview comes right before the `text` event that brings the real
characters: the window goes from the preview back to the text it holds and then to the result, never drawing both.
At a hand-over, the new session's preview, which holds the old one's result, comes after the text event that brings
that result, so it never names a character the window does not hold yet.

```ts
type PreviewsEvent = { items: Preview[] }
type Preview = {
  id: string                  // names the preview while it lasts; a client keeps it opaque
  user: User | null           // who types; null: their name is not known here (as in D3130)
  own_window: boolean         // typed in another window of this device, by its author, who is then named
  after: CharId | null        // the character before the words held; null: the head of the text
  char_range: CharRange | null   // the words held, by real ids, the ones the typist deleted included; null: none
  text: string                // what they read now, in place of char_range
  caret: number               // characters of text before the typist's caret, in Unicode scalar values (D3123)
}
```

The window that types in a lock session is never sent its own session's preview: it shows the locked text as its text,
with provisional ids (D3120). A preview whose words held no character that was there before and that reads nothing
is left out of the set.

Every preview has a number that grows, per session on the typing device and per claim between devices (D3162). The
number stays in the document host and is not on the wire: the host keeps, for each preview, the one with the greatest
number, and ignores one that is not newer, so that a preview arriving late by another path never overwrites a newer
one. The window's WebSocket keeps the order the host sends in, so the window needs no number.

**What it replaces.** #1053's `PreviewData` (`after`, `char_range`, `text`, `caret`), sent as the ephemeral event of the
kind `preview`, and that kind itself. `after`, `text` and `caret` stay as D3120 defined them, in the new `Preview`;
`char_range` may now be null; `id`, `user` and `own_window` are new; the ephemeral kind `preview` is gone. The ephemeral kind `typing`
stays as it is typed, `{ on: boolean }`, the ai's "is writing": lock sessions give it no use (D3120).

**Notes.**

*Why.* `PreviewData` had no key and no way to say that a preview is gone. With two people typing (the device's other
window, and a peer once Taiga #1061 passes previews between devices) a window could not tell which preview a new one
replaces, nor when to stop drawing one: at a release, a lost claim, going apart or the longest time. The `sender` of an
ephemeral event names a person, and one person may type in two places. A complete set says all of these at once, and a
client's rule is one line: replace what you hold. It reads like the other per-window sets of the cut.

*Own window.* `user` keeps the meaning D3130 gives it in `waiting` and `other_waited`: null only when the name is not
known here. Whether the preview is typed in the device's own other window is said by `own_window`, required on every
item; it is then the device's author, named as the welcome names this window's user. A client tells "you, in another
window" by `own_window` alone, never by comparing names, as one person may use one name on two devices. `held` and
`people` (D3107) carry the same pair. A `user` of null for the own window would read as "another device, unknown"
beside D3130. Until Taiga #1061 every preview is `own_window: true`.

*The id.* The device's own session is named by its id series `~k`; a peer's preview, from #1061, by its claim's id.
The client never learns the two forms: it compares ids and keeps them opaque. A session on an offline branch claims
nothing, so a claim's id alone could not name every preview.

*`char_range` null.* `Session::stretch_ids` includes the kept characters the session deleted, so the range is empty only
when the stretch held no character at all, as when typing at the head of an empty text, or after the branch lost the
kept ones (Taiga #1115). `after` alone then places `text`.

*Rejected.* (a) Keep `PreviewData` and key by `sender`: one person in two windows collides, and nothing says gone.
(b) Add `claim`, `number` and a "gone" kind to `PreviewData`: three additions for a client to get right, a claim that a
session apart does not have, and a number the ordered WebSocket does not need.

*Cost.* Every keystroke sends every preview the window shows, each with its whole text. With a few people typing and
stretches of a few words each, that is small. A large paste in a lock session makes its locked text long: after a
paste of 32,000 characters, every later keystroke sends about 32 KB to each other window, until the session ends.
The host compares a set with the one sent before it copies it, so a window whose set did not change costs nothing.
Sending only what changed in a long preview is left for later.

*Supersedes D3120 in part*, if agreed: D3120's "What it changes" gives `PreviewData` `after` and `caret`. Those stand,
in `Preview`. D3120 itself is left unchanged here: it is agreed, so its note waits for the owner.

*Reversal.* Going back to one ephemeral event per preview is a change at protocol 4's edge
(`crates/claudia-server/src/window/host_to_protocol.rs`) and in the web's drawing (#1056). The document host keeps its
previews as a set per window either way.

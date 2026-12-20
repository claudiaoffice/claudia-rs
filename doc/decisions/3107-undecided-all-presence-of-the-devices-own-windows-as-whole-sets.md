---
id: D3107
title: "Presence between a device's own windows goes out as whole sets: protocol 4's held and people"
status: undecided
applies-to: all
date: 2026-12-20
round: "E18.2 Presence and locks for the device's own windows (Taiga #1047)"
supersedes: []
superseded-by: []
---

# D3107 · Presence between a device's own windows goes out as whole sets: protocol 4's held and people

Protocol 4 gains two events, each the window's whole set now, sent when it changed, `[]` for none, as `previews` is
(#1054's decision on previews, on its branch `e18-3-typing-previews` until it merges):

- `held { items: HeldWords[] }`, every stretch of words someone else holds now. `HeldWords { id, user, own_window,
  after, char_range }`: `id` names them as the preview of what is typed there does, `~k` for this device's lock session
  k; `user` and `own_window` say who holds them (below); the held characters are `after`
  and every character from there to the end of `char_range`, as `PreviewData` places them, `char_range` null when the
  session deleted every word it held. The window that types is never sent its own lock (D3120).
- `people { items: WindowPlace[] }`, where every other window that shows a caret or a selection is. `WindowPlace { id,
  user, own_window, caret, selection }`: `id` is its connection's id in decimal; `caret` is
  `{ after: CharId | null }`, null after nothing, the start of the text, and the whole `caret` null when it is not
  shown; `selection` a character range or null.

**Who.** In `held`, `people` and `previews` an item's `user` means what it means in `other_waited` and `waiting`
(D3130): the person's name, null only when the device does not know it. A required `own_window: boolean` says the item
is this device's author in another window, "her in another window", and `user` is then her name, the welcome's `user`.
A window tells "her in another window" by `own_window` alone, never by comparing names: one person on two devices is
`own_window: false` with her name. Until #1061 every item is `own_window: true`.

Both name characters by real ids only (D3120). A caret or a selection end that is a provisional id is left out until
`named` gives its dot; a caret in words its author types in is placed by the preview meanwhile (the design skeleton's
§2.3). Protocol 4's welcome is unchanged, its `presence` empty: the window task sends `people`, then `held`, right after
it, each only when not empty.

In the document host, `WindowEvent::People(Vec<WindowPlace>)` and `WindowEvent::Held(Vec<HeldWords>)` carry the same
sets; the finishing step (D3094) works out what each window should be shown of the others after each command and sends
what changed, one comparison for every cause (a `look`, a `presence`, an edit, the idle time, a window that leaves), as
for the text (the design skeleton's Q4). The host's welcome carries them, so attaching sends no event.

**Notes.** The first proposal (Fable, 2026-12-20) kept protocol 4's shapes: one `ephemeral` presence per author with
`locked: true` for held words, which the web already read. It was dropped once #1054 made previews a whole set of their
own: with previews keyed by `id` and locks keyed by the sender's name, the web would join two differently keyed sources,
and an unlocked presence deletes a preview, a race between channels. Keyed by name, a device's own windows also
share one key, so two other windows overwrite each other in a third, and a window's caret and its held words collide.
`own_window` says "own other window" instead of the web inferring it from a sender equal to its own name. A first
version said it with `user: null`, which means the opposite in `other_waited` (D3130, "another device"): one reading
of `user` across the protocol keeps a window that reads it everywhere from getting peers wrong once #1061 sends them
(the coordinator's review, Fable's verdict, 2026-12-20).

Fable advised leaving `people` out until #1061, since no scenario of `one-device.feature` needs another own window's
caret; it is kept because #1047's description asks that two windows on one device see each other's presence, `look` as
the caret and `presence` as the selection. Dropping it is the owner's call.

Peers' locks still come as `ephemeral` presence with `locked: true` until #1061, which puts them in `held` with the
claim's dot as `id` and the claimant's name as `user`: the web unites both sources meanwhile.

A selection kept by the host is re-resolved after each command, so that a provisional id becomes its dot once `named`
gave it, and is forgotten when it names nothing (#1042's review).

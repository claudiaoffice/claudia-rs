---
id: D3134
title: "How the composes window draws others' carets, held words, previews and pending steps"
status: undecided
applies-to: composes
date: 2026-12-20
round: "E18.3 composes: text, the window's marks on one device (#1056)"
supersedes: []
superseded-by: []
---

# D3134 · How the composes window draws others' carets, held words, previews and pending steps

The composes window on a device draws what protocol 4 tells it of the others (`held`, `people`, D3107; `previews`,
D3133; peers' locked presence until Taiga #1061) over its text, as follows.

1. **Who.** A mark with `own_window` (D3107) is this device's own other window: its caret reads "You, in another
   window", its held words "Held by her in another window". Anyone else's reads their name, "Held by Ana", or
   "someone on another device" where `user` is null, as in `other_waited` (D3130). The window never decides it from a
   name: a peer may share this window's name. *Stopgap:* until #1061, a `locked` refusal on one device is always one's
   own other window, as the device leaves `held_by` out for any claimant today; the note says so then.
2. **Held words** take composes' look for colleagues in the text (`TextEditor.vue`'s zone): a tint in the person's
   colour and a 2 px underline, with "Held by …" as title and `aria-description`. The mark covers `char_range`; typing
   is refused from `after` through the end of `char_range` (D3107), so the character before the held words is not
   marked, but nothing can be typed right after it.
3. **Carets** take composes' caret with a name; a caret at the head of the text stands at the start of the first
   paragraph. A **selection** is the zone's tint alone.
4. **A preview** is drawn in place of the drawn characters of its `char_range` (or right after `after` when it has
   none), in the held look, with its typist's caret inside at `caret` (scalar values, turned into UTF-16). A preview
   whose characters the window does not draw is not drawn: the window draws its own text. A click inside a preview
   puts the caret at the nearer end of the words it replaces; the window's own caret inside them is drawn at the
   preview's start.
5. **The note** "Ana is typing here" or "You are typing here in another window" stays four seconds; a newer note is
   not cleared by an older one's time. The other notes (text loaded again, typing dropped, text not loaded) stay until
   the next key or click, as they tell of something lost.
6. **Pending steps** (glossary): while one waits, its words are marked with a dotted underline, "Waiting for Ben's
   words" as title and description, and a note says for whom ("Your words wait for Ben's"); once it went in, the mark
   goes, and the author and the one it waited for each see a note for four seconds. The step's words are the
   characters the `named` right before `waiting` gave ids, as a session that lost its lock is ended, named, then left
   waiting (D3107); a `text` between them leaves the words unmarked rather than mark others. The notes are a polite
   list of their own under the text note, so the next key does not take them away.

**Notes.**

*Why.* The scenarios (`one-device.feature`, `two-devices.feature`) and the owner's answers in Taiga #1056 say what is
shown, not how it looks; `design/` has no mock for it. The rule is to reuse composes' looks where they fit and to keep
the rest plain and in one place: the looks are in `TextEditor.vue`'s styles, the words in `window-words.ts`.

*Marking a pending step's words.* `waiting` names the step and what it waits for, not which characters are the step's;
guessing them from the step's id series would mark the wrong ones, as a result step's ids are the dots `named` gave.
Between two windows of one device no step waits (the device refuses with `locked`), so this is tested against a
scripted device only. A first version marked nothing; the owner's answer ("pending words are marked as waiting") is
binding.

*Rejected.* (a) The own other window's caret under the person's own name: it reads like a second person in the same
colour. (b) No caret for one's own other window: inside held words the preview's caret is the only sign of where the
other window types. (c) The held note in the same slot as the step notes: the next key clears that slot.

*Second opinion.* Fable agreed on each point and proposed the separate list for the step notes and the nearer-end
click.

*Changed on 2026-12-20, before agreement:* point 1 first read a `user` null, or this window's own name, as the own
other window; #1047's review gave `held`, `people` and (with #1054) `previews` an explicit `own_window`, so that a
null `user` means the same everywhere.

*Changed on 2026-12-23, before agreement (E18.2):* the bare window is gone, and the composes editor (`TextEditor.vue`)
draws all this. A selection has a dashed edge besides its tint, so that it is not told by its colour alone. The words a
preview stands in place of stay in the page, hidden, so that places in the paragraph are counted as before. The notes stand
in a strip above the footer (`TextNotes.vue`), which is not there while there is nothing to say.

*Reversal.* Each point is one function or one style rule: `caretName`, `heldByWords`, `stepNoteWords`
(`window-words.ts`), `NOTE_MS` (`text-note.ts`), `markSourcesOf` (`mark-sources.ts`), the `.theirs-held`,
`.theirs-selected`, `.theirs-pending` and `.peer-caret` rules.

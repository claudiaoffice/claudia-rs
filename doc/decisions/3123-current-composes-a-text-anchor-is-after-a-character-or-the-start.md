---
id: D3123
title: "A text anchor is the start of a text or right after a character, and stays at its character's tombstone"
status: current
applies-to: composes
date: 2026-12-18
round: "E18.3 composes: text, reading text and anchors (#1051)"
supersedes: []
superseded-by: []
---

# D3123 · A text anchor is the start of a text or right after a character, and stays at its character's tombstone

The text model's text anchor (`claudia_composes::TextAnchor`) is one of two places:

- **`Start`**, the start of the text, before its first character, its first paragraph break included;
- **`After(dot)`**, right after the character `dot`, visible or deleted.

The start of the text is not the start of a paragraph, which is right after the paragraph's break (D3122).

There is no "before a character". So a text anchor always sticks to the character before it. What anyone types right
after that character, at once or later, comes after the text anchor: a caret is not pushed along by another's typing
at the same place. This is protocol 4's text anchor, `after: CharId | null` (D3008, D3122), and nothing else.

**What it covers.** Only the places a view holds: the caret, a selection's ends, presence, a lock's ends, and the
`after` of a typing command (`replace_text`, `look`). What holds an object in text, and what a reference to a heading
points at, are not this decision's: they never sit at a tombstone, and each gets a decision of its own (Taiga #1111 and
#1112). Protocol 4's `{ text: { after } }` in `add_image`, `insert_reference` and the like only says where something is
put when it is made.

**A deleted character.** A text anchor after a deleted character stays where the tombstone stands, between the
characters that stood around it. An undo that revives the character puts the text anchor right after it again. Nothing
is rewritten to keep a text anchor valid. The kernel keeps every tombstone (D3031), and `Sequence::position_of` answers
for a tombstone as for a visible character. The nearest visible character before a text anchor can be read when a
caller needs one, but it is never stored in the text anchor.

**Offsets.** `TextAnchor::offset_in` and `TextAnchor::at` count visible characters, as the kernel's `char`s (Unicode
scalar values), with paragraph breaks counted. The unit is the same as for character ids (D3013's `start + k`), and the
same on every Unicode version. `PreviewData.caret` (D3120) is a count in this unit. Offset 0 is the start of the text,
and the start of the first paragraph is offset 1 when its break is the first character. `at` turns an offset into the
text anchor after the visible character before it. Reading that text anchor's offset gives the offset back. The other
way round, text anchor to offset to text anchor, is not the identity: a text anchor after a tombstone reads back as the
text anchor after the visible character before it, or the start. Many text anchors share one offset. A text anchor
whose character this replica has not received yet has no offset (`None`).

**Notes.** *Agreed* with the owner on 2026-12-18 (Taiga #1051), with one change: the decision covers only the places a
view holds. The owner's reason was that an object or a reference to a heading must not stay at a tombstone, which would
be bad UX.

*Why.* The task (#1051) asked for "a character id plus a side". Every text anchor of the cut is after a character or at
the start of the text: protocol 4's `look`, `replace_text` and the caret of D3120. A `Before` side would have no user,
and it would still need its own rules (before a tombstone, before a break) and tests. Adding a variant later costs
nothing that exists, while taking one away breaks its users, so after-only is the cheaper choice to reverse. Selections
are character ranges (D3008 `CharRange`), so they need no right-sticking end. The right-sticking end a presence mark or
a comment range might want is deferred work (Taiga #1110). Staying at the tombstone is the only rule that needs no
writes and reads the same on every replica.

*Rejected.* `Before(dot)` beside `After(dot)`, with an `End`. Re-anchoring to the nearest visible character when a
character is deleted, which would change what holders keep, differently on replicas that saw the delete at different
times.

*Costs.* If tombstones are ever pruned, a text anchor after a pruned character has no offset, so pruning must move it
first. The browser counts UTF-16 code units, so it converts offsets at protocol 4's edge (#1053), and it moves its caret
by whole graphemes. Offsets are read in O(log n) per text anchor.

*Tests.* `crates/claudia-composes/tests/text/anchors.rs`. Its property has two kernel replicas edit, undo and exchange
steps after the text anchors are taken. It checks that every text anchor keeps an offset within the text, that no
character visible then and now changes sides, that text anchors keep their order, that every offset reads back as
itself, and that both replicas agree after an exchange.

*Words.* The owner chose the names on 2026-12-18: `TextAnchor`, not `Anchor`, which protocol 4 uses for the union of
text, cell and slide (D3008); `TextAnchor::Start`, not `Head`.

*Second opinion (Fable).* Fable was given the options, and changed my lean from `Head | After | Before` to after-only:
`Before` would have no user in the cut, and an added variant is cheaper to reverse than a removed one. It agreed on
staying at the tombstone and on offsets in characters with breaks counted. It warned that text anchor to offset to text
anchor is not the identity, and that a text anchor may arrive before its character. It asked that the property cover a
revived character and order preservation. Each is in the tests.

Amended 2026-12-19 with the owner's agreement (Taiga #1124), wording only: protocol 4's `Span` became `CharRange`
(D3136).

Proposed amendment, 2026-12-19 (Taiga #1055), not yet agreed by the owner: the composes window, which holds no
tombstones, moves its own places (its caret, its selection's other end, the `after` of its edits not answered yet) off a
character someone else deleted, to the nearest character before it that stays, and so stores that character (D3131).
The device's text anchors keep this decision's rule. The window's caret then ends before a character where this rule puts
it after, when the deleted character is revived and when someone replaces the character before the caret (D3131 has the
example).

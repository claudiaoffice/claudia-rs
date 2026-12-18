---
id: D3123
title: "An anchor is the head of a text or right after a character, and stays at its character's tombstone"
status: undecided
applies-to: composes
date: 2026-12-18
round: "E18.3 composes: text, reading text and anchors (#1051)"
supersedes: []
superseded-by: []
---

# D3123 · An anchor is the head of a text or right after a character, and stays at its character's tombstone

The text model's anchor (`claudia_composes::Anchor`) is one of two places:

- **`Head`**, before the first character of the text, its first paragraph break included;
- **`After(dot)`**, right after the character `dot`, visible or deleted.

There is no "before a character". So an anchor always sticks to the character before it. What anyone types right after
that character, at once or later, comes after the anchor: a caret is not pushed along by another's typing at the same
place. This is protocol 4's text anchor, `after: CharId | null` (D3008, D3122), and nothing else.

**A deleted character.** An anchor after a deleted character stays where the tombstone stands, between the characters
that stood around it. An undo that revives the character puts the anchor right after it again. Nothing is rewritten to
keep an anchor valid. The kernel keeps every tombstone (D3031), and `Sequence::position_of` answers for a tombstone as
for a visible character. The nearest visible character before an anchor can be read when a caller needs one, but it is
never stored in the anchor.

**Offsets.** `Anchor::offset_in` and `Anchor::at` count visible characters, as the kernel's `char`s (Unicode scalar
values), with paragraph breaks counted. Offset 0 is the head, and the start of the first paragraph is offset 1 when its
break is the first character. `at` turns an offset into the anchor after the visible character before it. Reading that
anchor's offset gives the offset back. The other way round, anchor to offset to anchor, is not the identity: an anchor
after a tombstone reads back as the anchor after the visible character before it, or the head. Many anchors share one
offset. An anchor whose character this replica has not received yet has no offset (`None`).

**Notes.** *Why.* The task (#1051) asked for "a character id plus a side". Every anchor of the cut is after a character
or at the head: protocol 4's `look`, `replace_text` and the caret of D3120. A `Before` side would have no user, and it
would still need its own rules (before a tombstone, before a break) and tests. Adding a variant later costs nothing
that exists, while taking one away breaks its users, so after-only is the cheaper choice to reverse. The right-sticking
end a selection or a presence mark might want is deferred work. Staying at the tombstone is the only rule that needs
no writes and reads the same on every replica.

*Rejected.* `Before(dot)` beside `After(dot)`, with an `End`. Re-anchoring to the nearest visible character when a
character is deleted, which would change what holders keep, differently on replicas that saw the delete at different
times.

*Costs.* If tombstones are ever pruned, an anchor after a pruned character has no offset, so pruning must re-anchor
first. The browser counts UTF-16 code units, so it converts offsets. Offsets are read in O(log n) per anchor.

*Tests.* `crates/claudia-composes/tests/text/anchors.rs`. Its property has two kernel replicas edit, undo and exchange
steps after the anchors are taken. It checks that every anchor keeps an offset within the text, that no character
visible then and now changes sides, that anchors keep their order, that every offset reads back as itself, and that both
replicas agree after an exchange.

*Second opinion (Fable).* Fable was given the options, and changed my lean from `Head | After | Before` to after-only:
`Before` would have no user in the cut, and an added variant is cheaper to reverse than a removed one. It agreed on
staying at the tombstone and on offsets in characters with breaks counted. It warned that anchor to offset to anchor is
not the identity, and that an anchor may arrive before its character. It asked that the property cover a revived
character and order preservation. Each is in the tests.

---
id: D3246
title: "What counts as content of a package, and how it is checked that nothing is lost"
status: current
applies-to: all
date: 2026-12-27
round: "E18.10 Import, export, printing: the package crate (Taiga #1233)"
supersedes: []
superseded-by: []
---

# D3246 · What counts as content of a package, and how it is checked that nothing is lost

"Everything in a file" (D3242) means: every part, element, attribute and character. These are named as harmless for all
six formats, and dropped without an `Unread`:

- comments, processing instructions, prefixes and the order of attributes, which XML itself does not count as content;
- white space between elements, in a type that declares no characters;
- a document type declaration without declarations of its own, as old OpenDocument files have. It is not followed. One with
  declarations is refused.

**A part counts as read once somebody read it to its end** and its size and checksum were right. All other parts are what
`Package::unread_parts` gives. Whoever takes a part's bytes answers for what is in them.

**The check** reads a part, writes it again with every `Unread` put back where it was found, and compares it with the
original, both taken apart by a small reader of its own. It finds what is missing, invented, spelled in another way, out
of order, or white space that was dropped. A test over whole files expects no finding, or names each one that is right with its exact
spellings: `1` written as `true`. The writer of a real file never writes an `Unread`.

**Two parts of one name are damage,** since one of them would be lost. A part in another encoding than UTF-8 is refused as
damaged, never read wrongly.

**Notes.** Rejected: counting what the reader's functions touched. It would trust the reader to say that it kept what
it touched. Rejected: forgiving every difference in spelling or order for an element once it is named, since then `single`
read as `double` passes. What the check cannot find: two things a declaration itself calls the same. Second opinion
(Fable): asked for a reader of its own for the check, for exact findings and for the document type rule.

Agreed by the owner on 2026-12-27.

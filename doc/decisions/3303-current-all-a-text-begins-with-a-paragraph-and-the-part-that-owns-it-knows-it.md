---
id: D3303
title: "A text begins with a paragraph, and the part that owns it knows whether it is there"
status: current
applies-to: all
date: 2026-12-30
round: "E18.15 Text, tables and slides on one device (Taiga #1253)"
supersedes: []
superseded-by: []
---

# D3303 · A text begins with a paragraph, and the part that owns it knows whether it is there

1. Every text gets its first paragraph break in the step that makes what it belongs to: a text box, a table cell, a note. The
   body of a document already does (D3111).
2. Whether a text is still there is said by the part of the code that owns its name: the text of a box is there as long as
   the box is, and the body always.
3. Typing into a text that is gone is refused. What was typed in it before stays stored, and is there again when what it
   belongs to comes back.
4. What a step did is said by the same part, from what the step did to its own names (D3109). What no part knows is `other`.

**Notes.**

*Why.* Styles and lists hang on a paragraph, so an empty text box needs one. The kernel cannot say whether a text is there: it
keeps the characters of a removed text box.

*Rejected.* Texts that begin with nothing: reading, typing and formatting would each need a case for the empty text.

*Cost.* One character for each text, so one for each cell of a table in a text.

*Limits.* The rule is about how a text begins. Its first break can be deleted later, as the body's can; D3073 says how such a
text reads. Settles the open point "A text without a paragraph break" (Taiga #1114).

Agreed by the owner on 2026-12-30.

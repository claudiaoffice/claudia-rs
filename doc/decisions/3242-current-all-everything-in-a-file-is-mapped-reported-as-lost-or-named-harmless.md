---
id: D3242
title: "Everything in a file is mapped, reported as lost, or named as harmless"
status: current
applies-to: all
date: 2026-12-27
round: "E18.10 Import, export, printing: refinement (Taiga #995)"
supersedes: []
superseded-by: []
---

# D3242 · Everything in a file is mapped, reported as lost, or named as harmless

Nothing is dropped silently, on import or on export. A **loss** is something that is gone or comes along changed, with
where in the document it was and how many there were.

**What a person sees.** Ana opens a Word file with two footnotes. Before the document is made, claudia says that the
two footnotes come in as plain paragraphs at the end of the text, and she imports it or cancels. An export tells her
what the file cannot hold before it is saved. Without losses nothing is asked. The import's report stays with its entry
in the history, for everyone on the document.

**Words survive.** Text inside something claudia does not know comes in as plain text, and the thing is reported.
The words of a footnote come in as plain paragraphs at the end of the text, until claudia has footnotes. Comments,
headers and footers are not part of the running text: they stay out, words included, and are reported as gone.
Tracked changes come in as if accepted, and the report says so.

**How it is held.**

1. A file library puts whatever it does not know (a part, an element, an attribute, a value, a relationship) as an
   `Unread` into the value it belongs to.
2. The reader, the writer and the `Unread` of a type come from one declaration. A test over the corpora counts that what was
   read and what is unread is together what the file holds.
3. A mapping takes values apart field by field, so a new field does not compile until it is mapped or reported.
   `cargo xtask` refuses `..` and ignored fields in mapping crates, and Clippy refuses catch-all arms.
4. Reading and writing never give a result without its report.

`LossKind` is a closed list of things a person knows, never a name from the XML. What is harmless, such as Word's revision
ids, is listed per format with its reason. The window has the words, in the person's language.

**Notes.** The Python core noted losses by hand, wherever somebody thought of it, and missed some (its CODE-101 and
CODE-102). Codes instead of sentences stay from its D405. The price: a new field in a file library is a breaking release for
others who use it. What this cannot prove is that a mapped value looks right; the test documents and round trips do
that. Points 1 and 2 and the closed list come from a second opinion (Fable).

Agreed by the owner on 2026-12-27.

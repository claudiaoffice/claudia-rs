---
id: D3250
title: "What OOXML files share: relationships somebody answers for, and one form of alternate content"
status: current
applies-to: all
date: 2026-12-27
round: "E18.10 Import, export, printing: the Word library (Taiga #1233)"
supersedes: []
superseded-by: []
---

# D3250 · What OOXML files share: relationships somebody answers for, and one form of alternate content

`claudia-ooxml` holds what docx, xlsx and pptx share, and nothing of one format alone.

**Relationships.** A part is found by following a relationship by its type, transitional or strict, from the package on. No
part has a fixed name.

- **Whoever follows a relationship answers for it.** All others are unread. A part that was followed to but not read to its
  end is unread too.
- **What an unread relationship leads to belongs to it** and is not named again: a chart nobody knows is one thing, not a chart,
  its workbook and its colours. A part that nothing leads to is unread by itself.
- **A relationship by type that leads to no part stays unread.** Nothing outside the file is ever fetched.
- **Something unknown can be answered for with all it names** (`follow_all_in`): an unknown drawing and its picture are one loss.
- **Macros are answered for without being read.** They are named for what they are.

**Alternate content** (`mc:AlternateContent`). A file has the same thing in several forms, and exactly one counts, or words come
in twice. It is the first choice whose needed namespaces the format's library understands, else the fallback.

- The choices passed over (`skipped`) and the forms after the one taken (`not_taken`) are kept apart. A fallback may show less
  than a skipped choice; whether that is a loss is for the mapping.
- Where nothing stands in for the choices, as the fallback is missing or empty, the first of them is `Unread`, so it is
  reported and its words are found.
- A format has one list of what it understands, the same everywhere.

**Notes.** Rejected: reporting every unread part and every unread relationship, which names a picture three times. Rejected:
always taking the fallback, which has fewer shapes and is missing in some files. Theme, document properties, drawings and charts
come into this crate with the first story that needs them. Second opinion (Fable): asked for `skipped` apart from `not_taken`,
for the empty fallback, and for a way to fold a drawing and its picture into one.

Agreed by the owner on 2026-12-27.

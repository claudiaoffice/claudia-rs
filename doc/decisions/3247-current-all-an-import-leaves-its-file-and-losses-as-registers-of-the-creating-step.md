---
id: D3247
title: "An import leaves its file's name, format and losses as registers of the creating step"
status: current
applies-to: all
date: 2026-12-27
round: "E18.10 Import, export, printing: building the Word import (Taiga #1233)"
supersedes: []
superseded-by: []
---

# D3247 · An import leaves its file's name, format and losses as registers of the creating step

Ana imports `Report.docx`. The creating step of the new document sets three registers of the document, after its text and
beside its name (D3097), so that everyone on it can read weeks later where it came from and what did not come along:

| Register | Holds |
| --- | --- |
| `import-format` | A text, the file format's code: `docx`, `odt`. A step that sets it is an import |
| `import-file` | A text, the file's name without its folders, at most 255 characters |
| `import-losses` | Bytes: `{"losses":[{"kind":"footnote","effect":"changed","count":2,"spots":[{"paragraph":4}],"details":["…"]}]}` as JSON |

- **The codes never change.** Kinds, effects, formats and spots are written as codes of their own, not as the names in
  the Rust code. A test pins them and the whole form. Later versions add codes and fields; none is taken away.
- **An older version tells what it cannot name.** A kind or effect it does not know is still a loss, with its count. A
  spot or detail it does not know is passed over. A line it cannot read marks the report as incomplete. If the whole cannot be read, the
  import says so. Only an empty list means that everything came along.
- **It is read from the step, not from the document's registers,** which a later step could set again. Of two sets in one
  step the first counts. An import never refuses a step for what is in these registers: it is the creating step.
- **A detail** is a word of the file that says which one is meant, such as a font's name; at most 60 characters. It is
  never a sentence, which would have one language for good, nor a name from a file format. A line keeps at most three details and
  three spots.
- Names and details lose their control characters and the marks that turn the direction of writing, when written and
  again when read, so that no file can look like another one.

`claudia-office` writes and reads all of it (`ImportRecord`, `RecordedImport`). An engine never learns of losses: the host
adds the registers to the creating step the engine made, as it adds the name.

**Notes.** Agreed by the owner on 2026-12-27. The file's name goes to everyone on the document and stays in its history for good, like
every step's content; until redaction is built, nobody can take it out.

*Rejected.* (a) One register with everything: a report that cannot be read would take the file's name with it. (b) `postcard`, as
steps use: it does not describe itself, so an older version would lose the whole report as soon as a newer one adds a field.
D3052 rejected JSON for steps because one value can be written in several ways; that does no harm here, as the bytes are never
written again once the step is made. (c) The record's type in `claudia-exchange` or an engine: a file's name and format are
no part of a document's content, and a list of kinds there would have to grow in every engine. (d) A kind "unknown to this
version" within `LossKind`: a mapping could then report it. What a newer version recorded is a type of its own
(`NewerLoss`), apart from `LossKind::SomethingUnknown`, which is something in the file.

*Second opinion (Fable).* Agreed with the registers, JSON, reading from the step and an engine without losses. It asked for
the explicit empty list, the marks of direction, details that are data, and spots that a cell and a slide fit into. It would have
left making the registers to the host, so that `claudia-office` need not depend on the kernel. It does here: the kernel is below it,
and the names, the writing and the reading of the registers then stay in one place. It also proposed a version number of
the mapping; that can be added as a field once something needs it.

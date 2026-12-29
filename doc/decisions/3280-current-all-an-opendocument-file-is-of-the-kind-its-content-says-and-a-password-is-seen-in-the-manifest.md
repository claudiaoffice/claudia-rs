---
id: D3280
title: "An OpenDocument file is of the kind its content says, and a password is seen in the manifest"
status: current
applies-to: all
date: 2026-12-29
round: "E18.10 Import, export, printing: the OpenDocument library (Taiga #1234)"
supersedes: []
superseded-by: []
---

# D3280 · An OpenDocument file is of the kind its content says, and a password is seen in the manifest

`claudia-odf` opens odt, ods and odp files as packages, and reads texts.

- **The content says the kind:** the element in `office:body` of `content.xml`, not the file's name and not its `mimetype`. The type
  says only whether it is a template. Every text is read as one: templates (`.ott`), texts for the web, texts made of several files.
- **What cannot be read is told apart** (`OpenError`): no OpenDocument file; one of another kind, with the kind; one saved as a single
  XML file, with the kind; and one that is damaged, too large or protected. An encrypted Word file is "no OpenDocument file".
- **A password is seen in the manifest,** before anything else is looked at: when the content, the styles or the whole file
  (`encrypted-package`) is listed as encrypted. A password on macros alone is none on the file.
- **Macros, signatures and earlier versions are counted and never read** (`BesideTheContent`). The empty lists of macros that
  LibreOffice writes into files are none, and stay unread parts.
- **What odt, ods and odp share stands apart** from what only a text has: package, styles, paragraphs, tables and shapes in
  `file`, `styles` and `content`, the text in `text`. The first three never use the last.

**What a person sees.** Ana picks a table that Ben named `Prices.odt`, and claudia can say that it is a table. She picks a text with a
password, and claudia says so, and not that the file is damaged.

**Notes.** LibreOffice goes by the `mimetype` and opens a file with a wrong one as the kind it says (tried); then a table would come in as a
text without its cells. Since 2024 LibreOffice writes a file with a password as one encrypted part, and lists nothing else; before,
each part was encrypted by itself. Rejected: going by the parts a file has, as an encrypted file has none that is known. A missing
manifest is no error here, though LibreOffice refuses such a file. Second opinion (Fable): agreed, asked for the kind of a flat file to be
read from its root.

Agreed by the owner on 2026-12-29.

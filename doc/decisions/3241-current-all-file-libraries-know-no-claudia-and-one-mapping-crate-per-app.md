---
id: D3241
title: "File libraries that know no claudia, and one mapping crate per app"
status: current
applies-to: all
date: 2026-12-27
round: "E18.10 Import, export, printing: refinement (Taiga #995)"
supersedes: []
superseded-by: []
---

# D3241 · File libraries that know no claudia, and one mapping crate per app

Import and export of docx, xlsx, pptx, odt, ods and odp are built in layers. Each knows only those below it.

| Layer | Crates | Knows |
| --- | --- | --- |
| Mappings | `claudia-composes-office`, `claudia-computes-office`, `claudia-creates-office`, over `claudia-office` | file values and exchange values, no XML |
| Exchange values | `claudia-exchange`, below the engines | a document as plain values, without ids, history or branches |
| File libraries | `claudia-docx`, `claudia-xlsx`, `claudia-pptx` over `claudia-ooxml`; `claudia-odf` | a format in its own words, no claudia |
| Package | `claudia-office-package` | zip, XML, limits |

- The file libraries are our own, on `zip` and `quick-xml`. No other library for office files is used.
- OpenDocument is one crate, as odt, ods and odp share one schema.
- What a format inherits (parent styles, defaults, theme, placeholders) is resolved in its file library, once.
- What several apps share, such as a picture or a table, is one exchange value. Each engine defines its own whole
  (`ExchangeText`, `ExchangeWorkbook`, `ExchangeSlides`), makes its first step from it and reads it from a branch.
- A document passes in pieces: a text is one piece, a workbook many rows.
- A new feature brings its import and export with it.

A crate comes with the first format that needs it: E18.10 builds those for docx and odt.

**Notes.** The whole picture is `doc/notes/e18-10-architecture.md`. Changes the crate table of the transition plan. In the
Python core one module read the XML, mapped it and patched the kept file, so no part could be tested alone, and the
docx code depended on the OpenDocument package. Rejected: `ooxmlsdk`, which covers three of the six formats and
generates about 4 MB of types, most of which claudia never maps; we learn from its typed values and its test files. Rejected:
`calamine` and `rust_xlsxwriter`, which each cover only a part of a spreadsheet and only one direction. Second opinion
(Fable): agreed with the layers, asked for the exchange values below the engines and for pieces.

Agreed by the owner on 2026-12-27.

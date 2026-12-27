# E18.10: import and export of six office formats

Dec 27, 2026 · agreed by the owner · the rules are D3240 to D3246 · how it is built: `e18-10-build-plan.md`

It covers all six formats; E18.10 builds docx and odt, and the stories after E18.6 and E18.7 build the others on the
same parts.

## What the owner settled (2026-12-27)

1. E18.10 is composes only: docx, odt and print. The architecture is designed for all six formats first.
2. docx and odt start with plain text now, and every later feature brings its own import and export.
3. An export is always a fresh file. The imported file is not kept.
4. Our own libraries on `zip` and `quick-xml`, usable by others; we learn from `ooxmlsdk` and do not depend on it.
5. Loss reporting is central, for import and for export.
6. Printing stays in the window, with the layout library.
7. The sealed download and the exit record go to a story of their own (the owner, 2026-12-27). claudia's open export stays; `export_content` goes.
8. The six file libraries are licensed "MIT OR Apache-2.0", the rest stays GPL-3.0-or-later. They live in this
   repository and are published once docx and odt have proven themselves. Code ported into them from the GPL predecessor
   needs its copyright holders' consent.
9. A person sees the losses before a document is made or a file is saved, and can cancel. Without losses nothing is
   asked.
10. An import is one entry in the history, with its loss report for everyone. It cannot be undone.
11. Words always survive: text inside something unknown comes in as plain text, a footnote's words as plain paragraphs at
    the end. Tracked changes come in as accepted. Comments, headers and footers stay out and are reported.
12. The mocks are `doc/notes/mockups/e18-10/`: `1-import` and `2-export`; as a Penpot file `design/import-export.penpot`.

A format is good enough when every test file imports with its expected text and everything missing is in the report;
export and import again give the same document; LibreOffice opens every export, and the owner checks a few in Word; and
each golden file whose features composes has matches.

## What went wrong before

| In the Python core | What it led to | Here |
| --- | --- | --- |
| One module read the XML, mapped it to claudia's model and patched the kept file (`docx.py`, `odt.py`, `odp.py`: 1,000 to 1,900 lines each) | No part could be tested or changed alone | Reading a file and mapping it are separate crates |
| Every format had a second writer that patched the kept original | Two ways to write everything, with bugs of their own | One writer per format |
| A loss was noted by hand, wherever somebody thought of it | What nobody thought of was lost silently (CODE-101, CODE-102) | Nothing can be dropped without a loss: see "Losses" |
| Shared code lay where it was first needed (docx took its looks from the ODF package) | Word depended on OpenDocument | Shared code has its own crate below both |

## The layers

```mermaid
flowchart TB
  server["claudia-server<br/>jobs, limits, protocol"]
  subgraph claudia["claudia: knows documents"]
    ct["claudia-composes-office<br/>docx and odt"]
    cc["claudia-computes-office<br/>xlsx and ods"]
    cp["claudia-creates-office<br/>pptx and odp"]
    office["claudia-office<br/>OfficeFormat, Loss, LossReport"]
    engines["the engines<br/>composes, computes, creates"]
    ex["claudia-exchange<br/>paragraph, picture, table, chart, length, colour"]
  end
  subgraph files["file libraries: know no claudia, usable by others"]
    docx[claudia-docx]
    xlsx[claudia-xlsx]
    pptx[claudia-pptx]
    odf["claudia-odf<br/>odt, ods, odp"]
    ooxml["claudia-ooxml<br/>relationships, properties, theme, drawings, charts"]
    pack["claudia-office-package<br/>safe zip, XML, Unread"]
  end
  server --> ct & cc & cp
  ct & cc & cp --> office & engines
  office --> ex & pack
  engines --> ex
  ct --> docx & odf
  cc --> xlsx & odf
  cp --> pptx & odf
  docx & xlsx & pptx --> ooxml --> pack
  odf --> pack
```

- **Package** (`claudia-office-package`). Opens a zip within limits (size, ratio, number of parts, nesting, time), reads
  XML without external entities, and writes a package with the same bytes every time.
- **File libraries.** Each turns a file into typed Rust values that speak the format's own words (`docx::Paragraph`,
  `odf::Heading`), and such values into a file. OpenDocument is one crate, since its three kinds of file share one
  schema. The three Microsoft formats are three crates over a shared one. What a format inherits (parent styles,
  document defaults, theme, placeholders) is resolved here, once.
- **Exchange values** (`claudia-exchange`, and one whole per engine: `ExchangeText`, `ExchangeWorkbook`,
  `ExchangeSlides`). A document as plain values, without ids, history or branches. What several apps share, such as a
  picture or a table, is defined once below the engines, since engines may not depend on each other.
- **Mappings.** One crate per app maps file values to exchange values and back. A mapping never sees XML, and an engine
  never sees a file format.

E18.10 builds the package, `claudia-ooxml`, `claudia-docx`, `claudia-odf` (odt only), `claudia-exchange`,
`claudia-office` and `claudia-composes-office`. This changes the transition plan's crate table: one ODF crate instead of
four, `claudia-ooxml` for `claudia-opc`, and mappings apart from file libraries.

```mermaid
classDiagram
  class OfficeFormat~Piece~ {
    <<trait>>
    +open(bytes, limits) Result~PieceReader, ReadError~
    +write(source, limits) Result~File, WriteError~
  }
  class PieceReader~Piece~ {
    +next() the next piece or none, or a ReadError
    +finish() Result~LossReport, ReadError~
  }
  class File { bytes, report: LossReport }
  class LossReport { +losses() Loss[] }
  class Loss {
    kind: LossKind
    effect: Gone | Changed
    where_in_document
    detail
    count
  }
  class Unread {
    <<file libraries>>
    what: part | element | attribute | value | relationship
    name, raw text, path
  }
  OfficeFormat --> File
  OfficeFormat --> PieceReader
  PieceReader --> LossReport
  File --> LossReport
  LossReport o-- Loss
  Loss <.. Unread : the mapping says what it means
```

A document is read in **pieces**, and written in pieces. A text is one piece; a workbook is many rows, so it is never held
twice in memory. Whoever reads asks for the next piece until there is none (D3245), and then gets the loss report; a writer
asks its source in the same way. Pictures travel as handles with their bytes beside them.

## Losses

The rule: **everything in a file is mapped, reported as lost, or named as harmless.** What holds it:

1. **Every file value carries its `Unread`.** Whatever a reader does not know (a part, an element, an attribute, a value
   such as an unknown underline, a relationship) becomes an `Unread` in the value it belongs to.
2. **Reader, writer and `Unread` come from one declaration per type,** so nobody can forget to report. A test over the
   corpora counts: what was read and what is unread is together what the file holds.
3. **The compiler asks about the rest.** A mapping takes values apart field by field. A new field does not compile until
   it is mapped or reported. `cargo xtask` refuses `..` and ignored fields in mapping crates, and Clippy refuses
   catch-all arms on enums.
4. **No result without its report.** Reading ends with it, and writing returns it.
5. **Words survive.** Text inside something unknown is imported as plain text, and the unknown thing is reported.

Against noise, `LossKind` is a closed list of things a person knows (a table, a footnote, a font size), never XML names.
One table per format leads from names to kinds or to "harmless, because …". The same kind is one line with a count.
The window has the words, in the person's language.

The price: a new field in a file library is a breaking release for others who use it.

What this cannot prove is that a mapped value looks right. The facts of the test documents and the round trips do that.

## Adding a feature

Bold text, as an example: a field in the exchange paragraph, one in `claudia-docx`, one in `claudia-odf`, and the
mappings both ways. The compiler names every place that is missing.

## What we take from `ooxmlsdk`, and what not

- **Taken:** typed values per part, the split of package and parts, sheets read only when asked for, and its habit of
  running the LibreOffice and Apache POI test files.
- **Not taken:** generating every type from the schema. That gives about 4 MB of Rust for parts claudia never maps, and
  what is not mapped would look read. We declare the types we map; the rest is `Unread`.

## Assumptions and limits

- One import is one step at first, so an import over 4 MiB without its pictures (D3163), about four million characters,
  is refused with a message. Workbooks will need several steps, which the kernel must learn before E18.7's formats.
- Conversions run off the document host's own task and can be stopped, so a long export blocks nobody.
- Files are recognised by what is in them, not by their name. Encrypted files are refused with a message. Strict OOXML
  and flat ODF come later; the readers keep namespaces in one table so that they can.
- The layering check of the coding standards (§3) knows all the crates above, also those not built yet.
- The golden files hold features composes does not have yet. A case is compared once its features exist; until then the
  report must name what is missing.

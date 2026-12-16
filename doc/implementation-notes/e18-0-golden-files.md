# E18.0 · The golden-file corpus

What the Python core wrote for every file of its test-document library, kept as the answer that the Rust exporters of
M10 are checked against, and the Rust comparison that checks them (D3018).

```
source/test-documents/<fmt>/<feature>/source.<ext>          (the source at 52af93e)
        │ tests/golden/record.py: <fmt>_to_model, then model_to_<fmt>, writers' defaults
        ▼
tests/golden/<fmt>/<feature>/{source,export}.<ext> ──▶ claudia_golden::cases()
                                                            │
   an exporter of the Rust core (M10) ──export──▶ claudia_golden::compare(golden, ours) ──▶ [Difference]
```

| What                                                                         | Result                                |
| ---------------------------------------------------------------------------- | ------------------------------------- |
| the record: cases, office files and fonts written by `record.py`             | 49 cases, 6 office files, 9 fonts     |
| the record written twice, a few seconds apart                                | the same bytes, every file            |
| the stub exporter that writes the golden file, against every case            | passed                                |
| an export with one paragraph changed (`docx/lists`, "Milk" to "Oat milk")    | failed, naming the part and the place |
| every XML part of every export read and compared (a newline added to each)   | passed                                |
| `claudia-golden`'s tests, and the gate                                       | 36 passed; line coverage 99.5%        |

## How it is built

- **The record** comes from `record.py`, which runs with the source's own environment (`uv sync --frozen
  --all-packages`). For each library file it calls the format's importer and its fresh writer: `docx_to_text` and
  `text_to_docx`, `odt_to_text` and `text_to_odt`, `xlsx_to_workbook` and `workbook_to_xlsx`, `ods_to_workbook` and
  `workbook_to_ods`, `pptx_to_slides` and `slides_to_pptx`, `odp_to_slides` and `slides_to_odp`, with no `info`, no
  `rasterise` and no chart pictures. A case folder is named as in the library; the library's `docx/boxes-turned` and
  `odt/boxes-turned` have a `spec.py` and no file of their own, so they are no cases.
- **Same bytes every run.** The office writers set no dates and no random ids. fontTools writes the time a font is
  made into it, so `record.py` sets `SOURCE_DATE_EPOCH` to the time of commit 52af93e before it makes fonts.
- **`claudia-golden`** has four parts: `package` (the parts of a zip, compared by name), `xml` (a part as a tree of
  what counts), `tree` (the first place two trees differ, as a path like XPath's, with the expected file's names and
  1-based positions among siblings of the same name), and `corpus` (the cases under `tests/golden/`). A part is XML
  when its name ends in `.xml`, `.rels`, `.vml`, `.rdf` or `.svg`; two parts with the same bytes are the same without being read.
- **Whitespace.** Text that is only whitespace with a line break in it is dropped from an element that has elements
  among its children, unless `xml:space="preserve"` holds there: that is indentation. A space between two elements
  on one line is kept (in ODF it is the space between two spans), and so is the text of an element of text alone
  (`<w:t> </w:t>`). Other text is kept as written, leading and trailing spaces included. After the root element only
  whitespace, comments and instructions may stand.
- **Libraries.** `zip` 9.9.0 (MIT), with `deflate` only, reads the packages; `quick-xml` 0.42.0 (MIT) reads XML with
  its namespaces. Both are the base the plan chose for M10's format crates, so the comparison adds no library M10
  would not bring; the alternative, `roxmltree`, would have been a second XML reader beside `quick-xml`. Both are
  maintained, and their licences fit GPL-3.0-or-later. `zip` always builds `zeroize_derive`, which is still on `syn`
  2 while pyo3's macros are on `syn` 3; `deny.toml` lets the two stand side by side, build-time only, until
  `zeroize_derive` moves.
- **Fixtures for the conformance suite.** The six small files of `office_file` and the nine fonts of `font()` are
  written to `tests/fixtures/office/` and `tests/fixtures/fonts/made/`, and the suite reads them there; its charts
  test reads the workbooks of `tests/golden/<fmt>/charts/` in place of `source/test-documents/`. Its harness tests
  check that the helpers give the fixtures' bytes and load none of the source's packages. Two test files still
  write and read office files with the source's packages (`test_server_embedded_fonts.py`, `test_server_import.py`).

## Assumptions

- The Python core's fresh export, with the writers' defaults, is the reference; the server's download passed `info`,
  `rasterise` and chart pictures, which change some parts (metadata, the pictures of containers and charts).
- An XML part is named `*.xml`, `*.rels`, `*.vml`, `*.rdf` or `*.svg`; every office format at hand follows that.
- A package with two entries of one name is not refused: the zip reader keeps one of them, and the comparison
  cannot see the other. Whether a file is valid is the format crates' question in M10, not the comparison's.
- Prefixed names inside values (`mc:Ignorable="w14 wp14"`, `style:name` references) are compared as written.
- `compare` trusts its input: it reads our own corpus and our own exporters' output, so it applies none of the limits
  an importer must (coding standards §7).

## What could not be run

- A Rust exporter: there is none until M10; the stub stands in for one.
- `record.py` in CI: by D3018 it runs by hand; Ruff and mypy (`--strict`) were run on it locally, and nothing in CI
  checks it.

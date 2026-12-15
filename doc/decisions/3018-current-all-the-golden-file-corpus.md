---
id: D3018
title: "The golden-file corpus: the Python core's fresh exports, recorded once, compared part by part in Rust"
status: current
applies-to: all
date: 2026-12-15
round: "E18.0 The golden-file corpus"
supersedes: []
superseded-by: []
---

# D3018 · The golden-file corpus: the Python core's fresh exports, recorded once, compared part by part in Rust

The Rust core has no import and no export until M10. Until then, the only known answer for an office file is what
the Python core wrote for it. That answer is recorded now, while the source runs, and the Rust exporters of M10 are
checked against it.

- **The corpus** in `tests/golden/` has one case per file of the source's test-document library at commit 52af93e
  (49 files: docx 10, xlsx 9, pptx 5, odt 11, ods 8, odp 6). A case is a folder, named as in the library
  (`docx/lists`), with the file (`source.<ext>`) and the Python core's export of it (`export.<ext>`).
- **Only fresh exports are recorded.** The export is the file imported, then written new from the model by the
  format's own writer (`text_to_docx`, `workbook_to_ods` …), with the writers' defaults. The source's other path,
  patching the original file (`apply_edits_to_*`), is not recorded: M10 rethinks kept office files and is expected to
  drop it.
- **Imports are not recorded.** What the Python importer makes is a model of the Python core, whose shape the new
  kernel does not share. Imports are checked in M10 by porting the facts the library's `spec.py` files assert.
- **Recorded once, by hand.** `tests/golden/record.py` runs with the source's environment and writes the corpus. The
  source is read only, and two runs write the same bytes, so CI does not run Python to check the record. The same
  script writes the office files and fonts the conformance suite uploads into `tests/fixtures/`, made by the same
  writers.
- **The comparison** is the crate `claudia-golden`, in Rust, so that the tests of M10's format crates use it
  directly: two files are the same when they have the same parts and each part is the same. An XML part (a name
  ending in `.xml`, `.rels`, `.vml`, `.rdf` or `.svg`) is compared as a tree: names by namespace and not by prefix,
  attributes without order, references and CDATA as the text they stand for, and the line breaks and indentation
  between elements ignored unless `xml:space` preserves them (a space between two elements on one line counts: it
  can be the space between two spans of a paragraph). Nothing but whitespace, comments and instructions may stand
  outside the root element. Any other part is compared by its bytes. The first difference of each part is reported,
  with its place as a path.
- **What a person sees** is built on this comparison in M10 (M10 · Import, export, printing): there the format crates
  decide which differences from the Python core's export are accepted, each case's accepted differences listed with
  the decision that accepts them.

**Notes.** The comparison masks nothing: the Python writers set no dates, times or random ids, and all 49 exports were
byte for byte the same in two runs. A mask is added when a Rust exporter needs one, with the decision that needs it.
A value that holds prefixed names (`mc:Ignorable="w14 wp14"`) is compared as written. The third-party corpora
(LibreOffice's and Apache POI's test files) stay out: they are not ours to check in. Rejected: recording imports as
the Python model's JSON (it ties the check to the old model), recording the patched exports (likely dropped in M10),
regenerating the record in CI (the source cannot change), and a comparison in Python (M10's tests are Rust). Agreed
with the owner, 2026-12-15.

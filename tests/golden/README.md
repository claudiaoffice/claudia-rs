# golden

The golden files of import and export (D3018): for every file of the test-document library of `claudiaoffice/claudia`
at commit 52af93e, the file and what the Python core wrote for it. The Rust exporters of M10 are checked against them
with the crate `claudia-golden`.

| What                        | Is                                                                                        |
| --------------------------- | ----------------------------------------------------------------------------------------- |
| `<format>/<feature>/`       | One case, named as in the library's `test-documents/` (`docx/lists`, `odt/beyond-claudia/table`) |
| `…/source.<ext>`            | The library's file, copied as it is                                                      |
| `…/export.<ext>`            | The Python core's export of it: imported, then written fresh in the same format           |
| `record.py`                 | Writes all of the above from the source, and the fixtures named below                     |

49 cases: docx 10, xlsx 9, pptx 5, odt 11, ods 8, odp 6. The library's `spec.py` files are not here; their checks
are ported in M10, format by format. The files are claudia's own (made by the library's `_build_fixtures.py` or saved
by LibreOffice), under the repository's licence.

## Using it

A test of an exporter reads every case, exports it with the Rust core and compares:

```rust
for case in claudia_golden::cases(&claudia_golden::corpus_dir())? {
    let ours = export(&std::fs::read(&case.source)?);
    let differences = claudia_golden::compare(&std::fs::read(&case.export)?, &ours)?;
    assert!(differences.is_empty(), "{}: {differences:?}", case.name);
}
```

`compare` says where each part first differs, for example
`word/document.xml at /w:document/w:body[1]/w:p[3]/w:r[1]/w:t[1]/text()[1]: expected text "Milk", found text "Oat milk"`.
Namespace prefixes, the order of attributes and parts, and the line breaks and indentation between elements do not
count.

## Recording it

The record is made once and checked in; CI does not run Python for it. Only a change of `record.py` changes it. From
the repository's root, with the source at 52af93e in `source/`:

```sh
cd source && uv sync --frozen --all-packages && cd ..
source/.venv/bin/python tests/golden/record.py
```

Two runs write the same bytes. The script also writes, with the same writers, the files the conformance suite
uploads:

| Fixture                               | What                                                                           |
| ------------------------------------- | ------------------------------------------------------------------------------ |
| `tests/fixtures/office/small.<fmt>`   | `office_file` of `tests/conformance/suite/uploads.py`, one per format         |
| `tests/fixtures/fonts/made/*.ttf`     | `font()` of `tests/conformance/suite/fonts.py`: a font with one letter, per family and embedding rules |

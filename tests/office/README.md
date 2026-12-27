# office

Small office files, each with one or two things in it, for the scenarios of import (`doc/specs/e18-10/word-import.feature`).
The golden files (`../golden/`) have none of these. Unlike a golden file, one here has no export to compare with.

The files are written by a script, not by an office program, so that everything in them is there on purpose. LibreOffice
opens all but the four that nobody should be able to open.

| File, in `docx/` | What is in it |
| --- | --- |
| `letter` | Four plain paragraphs, one of them empty; nothing else |
| `letter-of-libreoffice` | Plain paragraphs with the properties LibreOffice gives each, which say nothing |
| `report`, `report-strict` | Three paragraphs and two footnotes; the second in the namespaces of strict OOXML |
| `forty-footnotes`, `endnotes` | 40 footnotes; one endnote |
| `comments-header-table` | 3 comments, a header and a table |
| `comment-header-footer` | The comment "Really?", the header "Draft", the footer "Page 1" |
| `look` | A heading, bold words and a list |
| `something-unknown` | Elements of a namespace nobody knows, with words in them, and a formula |
| `words-in-table`, `-form-field`, `-text-box`, `-footnote` | "Meet me at noon" in each; in the text box twice, as Word does |
| `table-of-bread`, `nested-table` | The rows "Bread, 2" and "Milk, 1"; a table in a cell of another |
| `tracked-changes` | Words, a paragraph mark and a row deleted and added, words moved, a changed look |
| `fields` | A page number, a field in the code of another, one over two paragraphs, a drop-down list without a result, an index entry |
| `content-controls` | Around a paragraph, a run, a cell, a row and in each other; one with a placeholder |
| `special-characters` | Hyphens, tabs, breaks, symbols, spaces that count and do not, a link |
| `macro` | A stand-in for a macro, in its part. It is not one and cannot run |
| `picture-from-the-internet` | A picture at `https://example.invalid/`, an address that never exists |
| `password` | **Not a really encrypted file:** a compound file with the two entries of one, both of zeros |
| `damaged` | The first half of `report` |
| `Holiday` | A picture (PNG) under the name of a Word file |
| `too-much-text` | 150,000 lines: 5.2 million characters in 85 KB, which is beyond what one import takes |
| `unpacks-to-very-much` | 67 KB that unpack to 64 MiB of blanks |

## Writing them

```sh
python3 tests/office/make.py            # writes the files
python3 tests/office/make.py --check    # says which are not as they would be written
```

It needs Python 3.12 or later and nothing else, and writes the same bytes on every system: `package.py` packs nothing
with `zlib`, whose output differs between versions. Another file is one more entry in `word.py`. A file made by hand is
not kept: the check names it.

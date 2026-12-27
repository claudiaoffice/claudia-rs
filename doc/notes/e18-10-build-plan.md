# E18.10: building the Word import

Dec 27, 2026 · the coordinator's plan for task #1233, with #1236 and #1237. The architecture is
`e18-10-architecture.md`, the rules are D3240 to D3243, the behaviour is `doc/specs/e18-10/word-import.feature`.

One session builds one slice. The coordinator does not code: it briefs, reviews every slice against "What must hold for
six formats", and joins them.

## The slices

| Slice | Builds | Needs | Touches |
| --- | --- | --- | --- |
| A · Package | `claudia-office-package`: the safe zip, the XML reader and writer, `Unread`, one declaration per type | — | its own crate |
| B · Exchange | `claudia-exchange`; `ExchangeText` and the creating step of an import in `claudia-composes`; `Loss` and `LossReport` in `claudia-office`; the layering check in `xtask` | — | its own crates, `claudia-composes`, `xtask` |
| C · Word library | `claudia-ooxml`, `claudia-docx`: paragraphs first, then what #1236 names; the missing Word test files | A | its own crates, `tests/golden` |
| D · Mapping | `claudia-composes-office`: docx to `ExchangeText`, the table of names to loss kinds; `OfficeFormat`; the check for `..` | B, C | its own crates, `xtask` |
| E · Device | a file comes in, its report goes out, Import makes the document or Cancel forgets it; off the document hosts' tasks, within limits | B, D, E18.14 | `claudia-server`, `claudia-protocol` |
| F · Window | the dialog as in mock 1, with the words for each loss kind | E, E18.14 | `web` |

A and B run side by side, then C, D, E and F. E and F wait until both tracks of E18.14 are merged, as they change the
same files. A person can try an import once F is in with plain paragraphs; C and D then grow kind by kind.

## What must hold for six formats

Checked in the review of every slice. A slice proves its part with a small test, not with a promise.

1. **No format's words below its library.** `claudia-office-package` names no Word, Excel or OpenDocument element. Its
   declarations are tried on a Word paragraph, a sheet row, a slide's shape and an `odf` paragraph, in tests.
2. **One schema, three kinds of OpenDocument.** Nothing in the package layer assumes OOXML's relationships: an
   OpenDocument package has a manifest and a `mimetype` part, stored first and not compressed.
3. **What repeats is read one after the other.** A part with a million rows is read in a bounded amount of memory. The
   declaration says which child repeats without end, and the reader hands those out singly.
4. **Order counts where the format says so.** Children of different kinds in one list (runs, links and tracked changes
   in a paragraph; shapes on a slide) keep their order.
5. **`Unread` sits in the value it was found in,** for parts, elements, attributes, values and relationships.
6. **Exchange values know no file format,** and no app but the one that owns them. What two apps share is in
   `claudia-exchange`, and only once a second app needs it or it plainly will (a paragraph).
7. **`LossKind` is a closed list that can grow by app** without the crates below knowing.
8. **The file libraries depend on nothing of claudia's** but each other (D3243). The layering check enforces it.

## Rules for the sessions

- Test first; the gate, `cargo mutants` on the changed files, and `/code-review` before a slice is done
  (`CONTRIBUTING.md`, "Definition of done").
- A design question goes to Fable first. What is settled that way is a decision marked undecided, for the owner. The
  numbers, of the range in `ranges.md`: A 3244 to 3246, B 3247 to 3249, C 3250 and 3251, D 3252 and 3253, E 3254 to 3256,
  F 3257; the coordinator keeps the rest.
- Read `doc/open-points.md` first. New words go into `doc/vocabulary.md`, as composite words that clash with nothing:
  the kernel has `Content`, the glossary has "place" and "original".
- Code from the Python core is GPL. In the six file libraries it is a reference for behaviour, never copied or translated
  (D3243).
- One implementation note per slice in `doc/implementation-notes/`. No Taiga comments, no pull request and no push: the
  coordinator does those.

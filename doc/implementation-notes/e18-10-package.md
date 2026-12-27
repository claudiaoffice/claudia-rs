# E18.10 · Office files as packages

Slice A of `doc/notes/e18-10-build-plan.md` (Taiga #1233). The decisions are D3244 to D3246, over D3241 to D3243.

| Item | Where, in `crates/claudia-office-package/src` | What it is |
| --- | --- | --- |
| `Package`, `PackagePart`, `PackageWriter` | `package.rs`, `package_writer.rs` | Opens a zip within `ReadLimits`, unpacks parts as they are read, knows which nobody read; writes one |
| `XmlReader`, `XmlWriter` | `xml/` | XML by namespace, one child after the other |
| `Unread`, `UnreadKind` | `unread.rs` | What a reader did not know, with name, raw text and `FilePosition` |
| `xml_type!`, `xml_choice!`, `xml_value!` | `declaration/macros.rs` | The declarations; what each kind of field does is in `declaration/steps.rs` |
| `Streaming` | `declaration/streaming.rs` | Children without end, one at a time |
| `conservation::check`, `check_streamed` | `conservation.rs` | The check that nothing was lost |

## For the file libraries built on it

- One table of `Namespace`s, `pub const W: Namespace = Namespace::new("w", "…").also(&["…strict…"])`. The macros need the
  name alone (`W`) in scope.
- Read a part with `XmlReader::new(package.part(name)?).read_root::<T>(&W, "styles")`, or `stream_root` for one with children
  without end, then `finish`. Only `finish` (or `read_root`) makes the part count as read.
- `Package::unread_parts` gives the parts nobody read. Relationships are the library's own; what it does not follow is
  `Unread::relationship`.
- `Unread` in a list stands in its place; words in it are read with `XmlReader::inside` and the library's own types.
- Declare `xml:space` on the type for Word's text (`attribute space: String = XML "space"`) and set it when words begin or
  end with a space. Neither the reader nor the writer does it, as it is Word's rule that spaces are else dropped.
- `mc:AlternateContent` can be declared where it occurs, as a type with its choices, whose items are the parent's.
- Run `conservation::check` over every part of the test files, and name each finding that is right with its exact
  spellings. `tests/golden_files.rs` does it with a type that knows nothing.
- The same namespace table goes to `XmlWriter::new`. Of two with one prefix, the first is declared on the root.

## Assumptions

- The default limits are 256 MiB, 1 GiB unpacked, 200 times for a part over 1 MiB, 10,000 parts and 128 elements deep. The
  device chooses its own; 128 deep fits the 2 MiB stack of a thread, tried without optimising.
- The number of parts is counted by the signatures in the file before the zip is opened. The parts of an office file stored
  unpacked inside another count too, so a file with very many embedded ones may be refused as too large.
- A compound file with an entry `EncryptedPackage` is protected with a password. An old `.doc` is no package. A zip with one
  encrypted entry is protected too. `OpenDocument` names encrypted parts in its manifest, for `claudia-odf` to look at.
- Bytes in a file before the zip begins are not accepted, nor two parts of one name.
- "The same bytes every time" holds for one version of `zip` and its packing code. Another version may pack differently.
- A character XML does not have makes a part damaged on reading, and is an error on writing. The mapping has to
  take such characters out of a document's text before it is written, and say so.
- An unknown value is kept beside its attribute, whose field is then `None`.

## Limits

- Parts in UTF-16 are refused as damaged. Office programs write UTF-8.
- What is held of a part without `streams` is not bounded but by the unpacked size, and an element that is captured is
  held whole. A value takes several times the size of its XML.
- Beside `streams`, only `attribute`, `child` and `children` are of use.

## Measured

A row with a million cells: about 1.2 s with a release build, holding one cell at a time and less than 4 KiB of the file
ahead (`a_row_of_a_million_cells_is_read_one_cell_at_a_time`). In debug builds `quick-xml` and this crate are optimised,
as the test took 23 s else.

## Dependencies

- `flate2` 1.1.11 with `zlib-rs`, which `zip` brings in the same version. `zip` can unpack only one part at a time from one
  archive; a document and its styles have to be readable side by side. The alternative was to hold each part whole.
  Maintained by the rust-lang organisation, MIT or Apache-2.0.
- `quick-xml` and `zip` are those of `claudia-golden`, MIT.
- The crate has no code of the Python core. Its licence texts are beside its `Cargo.toml`.

## Bugs found

None outside this crate. The review of it found five, all fixed with a test.

## Mutants that survive

`cargo mutants` on the crate: 405 mutants, 74 of which do not build. One survives, and nine run into the time limit.

- `<` with `<=` in `XmlWriter::write_when_full`: they differ only when exactly 32,768 bytes are held, which then go to the
  target one call later. What is written is the same.
- The nine that run out of time read or write without end, which is how the tests notice them.

The run was made without the two long tests (the million cells, the golden files); what survived it was tested again.

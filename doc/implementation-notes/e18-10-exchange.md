# E18.10 · Exchange values, the loss report and the layering check

Slice B of `doc/notes/e18-10-build-plan.md` (task #1233). What it settles is in D3247 to D3249, all agreed by the owner on 2026-12-27. Nothing calls it
yet: slice D maps Word files to these values, slice E makes documents of them.

| Where | What |
| --- | --- |
| `claudia-exchange` | `ExchangeParagraph`: a paragraph of plain text in one form (D3248). Its docs say how tables, pictures, lengths and colours join |
| `claudia-composes`, `exchange_text.rs` | `ExchangeText`: `creating_step()` makes the primitives, `of(sequence)` reads a branch's text; `EXCHANGE_TEXT_LIMIT`, `TextTooLong`, `body_key()` |
| `claudia-office` | `Loss`, `LossKind`, `LossEffect`, `LossSpot`, `LossReport`, `FileFormat`; `ImportRecord` and `RecordedImport` (D3247) |
| `xtask`, `layering.rs` | The layers and what each may use; a step of the gate, and `cargo xtask layering` alone (D3249) |

## For slice D

```rust
let mut report = LossReport::default();
report.add(Loss::new(LossKind::Footnote, LossEffect::Changed).at(LossSpot::Paragraph(number)));
let text = ExchangeText::new(words.iter().map(|words| ExchangeParagraph::new(words)).collect());
// Export: what a branch shows now.
let text = ExchangeText::of(view.content().text(&body_key())?);
```

The report puts losses in order and together, so a mapping adds each where it finds it. Endnotes are `Footnote`s to a person
until the owner says otherwise. A new kind is a variant of `LossKind`, its place in `ALL` and its code; the compiler asks the
window's side for its words.

## For slice E

```rust
// When the file is picked: nothing is made, and TextTooLong is known here.
let mut step = text.creating_step()?;
// When Import is pressed: the name as today, then the record.
step.0.push(name_register);
step.0.extend(ImportRecord::new("Report.docx", FileFormat::Docx, report).registers());
replica.create(author, time, step, &rights)?;
// The history, on every device (#1238).
let imported: Option<RecordedImport> = RecordedImport::of(&step.payload);
```

`creating.rs` in `claudia-server` has the key `body` as a constant of its own. It should use `body_key()`, and
`ExchangeText::new(Vec::new()).creating_step()` for a new compose: they make the same step.

## Why it is cut like this

An engine is below `claudia-office`, so it cannot name a loss. It need not: a creating step is a list of primitives, and the
text's are the engine's, the record's are `claudia-office`'s, the name's the host's. Each is made by whoever knows it, and the
host joins them. The only thing they share is room, which D3248 divides once.

## What must hold for six formats

Points 1 to 5 of the build plan are the file libraries'. The others:

| Point | Held by |
| --- | --- |
| 6 · Exchange values know no format and no app | `an_engine_uses_no_other_engine_no_loss_and_no_file_format`; `claudia-exchange` may use no layer at all |
| 7 · `LossKind` can grow without the crates below knowing | The same test: no engine may use `claudia-office`. `must_not_break_an_older_version_tells_that_a_newer_one_lost_more` reads a pivot table and a cell this version does not know |
| 8 · File libraries use only each other | `must_not_break_a_file_library_uses_nothing_of_claudias_but_file_libraries`, for each of the six against every other crate |

A workbook gets an `ExchangeWorkbook` in `claudia-computes`, slides an `ExchangeSlides` in `claudia-creates`, each with its own
creating step and reading, over the values in `claudia-exchange`. Their kinds, such as a pivot table or a transition, are
variants of `LossKind`; a cell and a slide are variants of `LossSpot`; `FileFormat` gets theirs. `ImportRecord` stays as it is.

## Assumptions

- A comment, a header or a macro that is gone has no spot; its count is enough. No window shows spots yet.
- Headers and footers are one kind, as in mock 1. Their count is there, and the window may leave it out, as for the look of words.
- A picture is a kind already, since the scenario of a picture from the internet needs one to be reported.
- Losses of one kind that are gone in one place and changed in another are two lines, one under each heading.

## Left for later

- Undo must never take back the creating step (`doc/open-points.md`): of an import, that is the whole text. It is in the
  kernel's `Stacks::of`; no window can undo yet.
- The room beside the text (`BESIDE_THE_TEXT`) moves below the engines when a second engine makes creating steps. A workbook over
  4 MiB needs an import of several steps, which D3240 leaves open.
- Lines and tabs inside a paragraph have not been tried in the composes window.

## Mutants

`cargo mutants --in-diff` on the slice's code: 125 mutants, 102 caught, 22 unviable, none missed. One runs into the time limit,
which counts as caught: `>` turned into `<` in `keep_first` loops for ever.

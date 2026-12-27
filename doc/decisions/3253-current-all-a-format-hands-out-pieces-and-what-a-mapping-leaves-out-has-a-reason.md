---
id: D3253
title: "A format hands out pieces and never without its report, and what a mapping leaves out has a reason"
status: current
applies-to: all
date: 2026-12-27
round: "E18.10 Import, export, printing: the mapping of Word files (Taiga #1233)"
supersedes: []
superseded-by: []
---

# D3253 · A format hands out pieces, and what a mapping leaves out has a reason

**The trait** is `OfficeFormat` in `claudia-office`, one implementation for each format in the mapping crate of its app.

- **Whoever reads asks for the next piece** (D3245). `next_piece` takes the reader and gives back a piece with the reader, or the
  end with the report. So nobody reaches the end without the report, or asks for more after it. The architecture note's sink is
  `read_all`, built on it.
- **A text is one piece,** a workbook a sheet or a row, slides one slide. A picture is a handle in the piece that shows it, and its
  bytes are a piece of their own.
- **Whoever writes hands in piece after piece,** and there is a file only after `finish`. A document whose pieces ended too early
  never looks like a whole one.
- **`ReadError` has five cases,** each with other words and another way out for a person: not this format, a password, damaged, too
  large, stopped. Too large is a limit of the file and a text that no document can be created with alike. It has nothing of the
  file in it, so it may be logged.
- **A report is known only at the end.** To show it before anything is made, a file is read once for the report, and once more or
  from memory for the document. The same file gives the same both times.

**The check.** `cargo xtask mappings`, a step of the gate, reads the code of the mapping crates:

- no `..` in a pattern, no field bound to `_` or to a name that begins with it, no `let _ =`;
- each crate turns on Clippy's `wildcard_enum_match_arm`, which refuses an arm for all the rest of an enum.

What is left out on purpose is bound to its name and given to `let_go` with one of a closed list of reasons (`LetGo`).

**What a person sees.** Nothing of this, but that a report has no gaps.

**Notes.** Rejected: an iterator of pieces for writing, as one that ends early looks like one that ended. Rejected: reasons as free
text, which nobody reads after the third. Rejected: refusing to read a field by its name, which every method does with `self`. The
check cannot see such a field whose neighbours are forgotten, a value that a method or an iterator drops, an `if let` that is
silent about the other variants, or a pattern inside a macro other than `matches!`. The review looks for these. `syn` 3 reads the
code; it was in the build already. Second opinion (Fable): agreed with the reader that is taken, asked for the writer to take
pieces, and for the closed list of reasons.

Agreed by the owner on 2026-12-27.

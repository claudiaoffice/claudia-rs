---
id: D3245
title: "Children without end are asked for one after the other"
status: current
applies-to: all
date: 2026-12-27
round: "E18.10 Import, export, printing: the package crate (Taiga #1233)"
supersedes: []
superseded-by: []
---

# D3245 · Children without end are asked for one after the other

A type declares with `streams` which of its children repeat without end: the rows of a sheet, the paragraphs of a text.
They are not held in the value. Whoever reads asks for the next one, and only that one is in memory (`Streaming`).

- **A streamed child can stream itself.** An `ods` file has all sheets in one part, each with its rows: whoever reads
  asks for a sheet, asks it for its rows, and then for the next sheet. A Word text is the same: document, body, paragraph.
- **What stands before the items is there with the first of them,** such as the widths of a sheet's columns. If a file
  has it later, it is an unknown item: whoever took the first item relied on it.
- **An unknown child is an item in its place,** except before the first item: there it is in the value's `unread`, as something
  known may still follow it, such as a sheet's column widths after an element nobody declared.
- **Forgetting is an error.** Asking for the next sheet before the last one was read to its end fails, and so does
  finishing before the last item. Nothing is skipped.
- Writing goes the same way: start, item after item, end.

The items are always a list of kinds (`xml_choice!`), so that an unknown one is handed out in its place.

**Notes.** The architecture note first said that a reader hands pieces to a sink. That can still be built on this, in the mapping
crates; the other way round it cannot. Rejected for this crate: calling a function for every item. It saw only the
outermost element, and "the stream of a child is passed up" could not say "many sheets with many rows". Second opinion
(Fable): asked for this change, with the `ods` example.

Agreed by the owner on 2026-12-27.

---
id: D3286
title: "A file that can't be imported is refused with the reason of the format that knows it, and its name counts only when none does"
status: current
applies-to: all
date: 2026-12-29
round: "E18.10 Import, export, printing: slice K (Taiga #1234)"
supersedes: []
superseded-by: []
---

# D3286 · A file that can't be imported is refused with the reason of the format that knows it, and its name counts only when none does

With more than one format, each is asked, and the first that reads the file has it (D3254). If none does, one of them may still know what it is (D3284).

**What a person sees.**

| Ana picks | claudia says |
| --- | --- |
| `Prices.ods` | Prices.ods is of a kind that claudia can't import. claudia imports Word and OpenDocument texts here. |
| the same file, renamed to `Letter.odt` | Letter.odt is of a kind that claudia can't import. It is a table with another name. claudia imports … |
| `Letter.fodt` | Letter.fodt is of a kind that claudia can't import. Save it as .odt in the program it comes from, then import it again. |
| a picture called `Holiday.odt` | Holiday.odt is not an OpenDocument file. It is a picture with another name. claudia imports … |

**The rules.**

- **A password, damage, too much text and too long a time end the search.** A format says them only of a file that is its own, or that no format could read.
- **A file of another kind, and a single XML file, don't.** Another format may read it. The reason is told if none does, whatever the file is called.
- **The name counts only for a file that no format knows.** Then it may say what the file is not.
- **What it is instead** stands in a second sentence only if the file is called like one that claudia imports. Nobody has to be told that `Prices.ods` is a table.

**The protocol** (added to the answer of D3254):

| | |
| --- | --- |
| `unknown_kind` with `looks_like` | now also `spreadsheet` and `presentation`, beside `picture` |
| `single_xml_file` | a new reason, always with `save_as`: the format that would be imported |

`save_as` is the format that said so, if documents of its app hold what the file does: a text goes with composes, a table with computes, a presentation with
creates. A flat table (`.fods`) is `unknown_kind` today, since saving it as `.ods` wouldn't help. Once ods is in the list of formats, the same file becomes
`single_xml_file` with `ods`. Neither the protocol nor the dialog changes its shape.

**Notes.** *Rejected:* `named_as` for a table called `Letter.odt`, with "is not an OpenDocument file", which it is. *Rejected:* a sentence of its own for a
flat file for which nothing helps. *Rejected:* always saying what the file is.

Second opinion (Fable): the same rules and codes, and asked that `single_xml_file` always has a way out. It would have said "is saved in a form that claudia
can't import" of a flat file, since texts are a kind that claudia imports. The agreed scenario says "this kind of file", as here.

Agreed by the owner on 2026-12-29.

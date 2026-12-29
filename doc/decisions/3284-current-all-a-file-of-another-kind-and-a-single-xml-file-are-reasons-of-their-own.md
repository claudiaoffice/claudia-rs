---
id: D3284
title: "A file of another kind and one saved as a single XML file are reasons of their own"
status: current
applies-to: all
date: 2026-12-29
round: "E18.10 Import, export, printing: the mapping of OpenDocument texts (Taiga #1234)"
supersedes: []
superseded-by: []
---

# D3284 · A file of another kind and one saved as a single XML file are reasons of their own

`ReadError` had five cases (D3253). Two more ask for other words and have another way out for a person:

- **`OtherKind(kind)`:** a file of the same programs, but not what this format reads, such as a table where a text is asked for.
- **`SingleXmlFile(kind)`:** one saved as a single XML file (`.fodt`). Saved in the usual way it may do.

The kind is a text, a spreadsheet, a presentation, or something else that claudia has no app for. Neither has a word of the file in it, so both may be
logged.

**Another format is still asked.** Both say that *this* format does not read the file, like `NotThisFormat`. Whoever has several formats asks the
next one, and tells the person this reason only if none reads it.

**What a person sees.** Once the dialog has the words (slice K): Ana picks `Prices.ods`, and claudia says that it can't import this kind of file yet, and which it
can. For `Letter.fodt` it says that saving it as `.odt` helps. Until then both are refused as before.

**Notes.** The kind stands in both, since "save it as .odt" would be wrong for a flat table. An encrypted Word file stays `NotThisFormat` for
OpenDocument. Rejected: one case for both, as what helps differs. Second opinion (Fable): asked for the kind in both, and for the next format to be asked.

Agreed by the owner on 2026-12-29.

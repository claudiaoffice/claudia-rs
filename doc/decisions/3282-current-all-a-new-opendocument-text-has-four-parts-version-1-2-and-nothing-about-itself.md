---
id: D3282
title: "A new OpenDocument text has four parts, version 1.2 and nothing about itself"
status: current
applies-to: all
date: 2026-12-29
round: "E18.10 Import, export, printing: the OpenDocument library (Taiga #1234)"
supersedes: []
superseded-by: []
---

# D3282 · A new OpenDocument text has four parts, version 1.2 and nothing about itself

`write_text_file` writes `mimetype` (first, not packed), `content.xml`, `styles.xml` and the manifest, and no other part.

- **No `meta.xml`.** It is where programs put who wrote a file, when, and with what. Without it there is no place for a name.
- **`styles.xml` has one style,** `Standard`, without a look. Every paragraph names it, so LibreOffice shows "Default Paragraph Style".
- **Version 1.2** of the format, which every office program of the last ten years reads. A newer number helps nobody, as nothing newer is used.
- **Every space comes back,** also with a reader that keeps to the standard: a space is written as one only between two words, else as
  `text:s`.
- The same text gives the same bytes.

**What a person sees.** Ben opens Ana's file and reads her paragraphs in his own font and page size. Under File > Properties there is no author and no date.

**Notes.** LibreOffice 26.2 opens the file, saves it again, and it comes back the same (`libreoffice_saves_the_same_text`). Nobody has opened it
in Word yet. The font and the page are those of whoever opens the file, as for Word files. Second opinion (Fable): agreed.

Agreed by the owner on 2026-12-29.

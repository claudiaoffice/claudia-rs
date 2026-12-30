---
id: D3290
title: "claudia prints with a font of its own: Inter, kept in the repository and part of the web build"
status: current
applies-to: all
date: 2026-12-30
round: "E18.10 Import, export, printing: slice M (Taiga #1239)"
supersedes: []
superseded-by: []
---

# D3290 · claudia prints with a font of its own: Inter, kept in the repository and part of the web build

**What a person sees.** Ana prints on the train as at home, and Cem gets the same pages on his computer, whatever fonts either has.

- **One font for now:** Inter, upright, in all weights. It draws the one style a text has today and the page numbers, with the letters of Latin, Greek,
  Cyrillic and Vietnamese. An italic, a serif or a typewriter font comes with the story that lets people choose one, as an entry in `own-fonts.json`.
- **The file is in the repository,** in `web/public/fonts`, with its licence (SIL Open Font License 1.1) beside it. It makes the web build 877 KB larger, of
  9.4 MB. The device serves it like every other file of the build.
- **It is checked twice** by SHA-256: before each build, which stops if a font or a licence is damaged, missing or not pinned, and in the browser when
  it is loaded. The file's address has part of its hash, so a browser never keeps an old one for a new one.
- **Nothing is hyphenated on a device** until a text has a language there, and nobody is told so.

**Notes.** *Rejected:* fetching the font during the build. A build without the internet works today, and would not any more. *Rejected:* the npm packages the
screen's fonts come from. They hold only WOFF files, which the layout can't read. *Rejected for now:* more fonts for more signs. JetBrains Mono would add
frames and a few signs of mathematics; Arimo rare Latin letters and Hebrew, but the layout can't order Hebrew words in a line yet, and a wrong text is
worse than a box. No font of the starter set has ☐, ✔ or ☎.

The windows of computes and creates, and of texts that still run on a server, print with that server's fonts as before.

Second opinion (Fable): the same on Inter alone and on keeping it in the repository.

Agreed by the owner on 2026-12-30.

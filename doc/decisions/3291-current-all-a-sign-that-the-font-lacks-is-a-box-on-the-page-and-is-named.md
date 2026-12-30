---
id: D3291
title: "A sign that the font lacks is a box on the page, in the preview as on paper, and is named before anything is printed"
status: current
applies-to: all
date: 2026-12-30
round: "E18.10 Import, export, printing: slice M (Taiga #1239)"
supersedes: []
superseded-by: []
---

# D3291 · A sign that the font lacks is a box on the page, in the preview as on paper, and is named before anything is printed

**What a person sees.** Ana's text has "你好" and "🙂". The preview says: "Some signs can't be printed: the font has no letters for 你 好 🙂. A box stands in
their place, and the rest is printed."

- **Each sign is named once,** in the order of the pages, at most 20 of them, and then how many more there are.
- **A sign is what a person sees as one:** a family, a flag, a hand with its skin colour, a letter with its accents. If only a part of it is missing, all of it is a box.
- **What nobody sees is not named** and leaves no box: tabs, line ends, joiners, control characters.
- **The preview shows the same box.** Until now the browser drew such a sign with a font of the computer, and the paper had a box.
- **It holds for texts, sheets and slides,** the words in SVG pictures among them, as it works on the finished pages. It also counts words that a box cuts off.
- **No other font is searched for the sign.** With one font there is none.

**Notes.** *Later, with more fonts:* a letter that one font lacks and another has could be drawn with the other. The width of the letters decides where lines break,
so it can't be done on the finished pages. It takes a second font in the paragraph's style, a font for each glyph where words are shaped, and glyph
runs split by font: about 70 lines and their tests. It matters once titles are drawn in Fraunces, which has no Greek and no Cyrillic. *Rejected:* noting a missing sign
where a paragraph is laid out. Paragraphs are laid out several times, SVG pictures not at all there.

Second opinion (Fable): the same on the finished pages as the place, on the box, and on no other font yet.

Agreed by the owner on 2026-12-30.

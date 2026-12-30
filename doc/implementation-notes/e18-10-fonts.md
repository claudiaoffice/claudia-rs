# E18.10 · claudia's own font for printing, and the signs it does not have

Slice M of `doc/notes/e18-10-build-plan.md` (Taiga #1239). Decisions: D3290 (the font), D3291 (missing signs). The owner agreed to both and to the new sentences on 2026-12-30.

| Where | What |
| --- | --- |
| `web/public/fonts/inter/` | `Inter-29160a80.ttf` (876,576 bytes, 461 KB packed) and its licence, `OFL.txt` |
| `web/app/lib/print/own-fonts.json` | The pins: SHA-256, size, axes, licence, and the address each file came from |
| `web/scripts/own-fonts.mjs` | The check before `npm run build` and `npm run dev`. It fetches nothing |
| `web/app/lib/print/assets.ts` | `PrintAssets.own()` for a device, `PrintAssets.ofServer()` for the windows on a server (was `load`) |
| `web/app/lib/print/source.ts` | `PrintSource.assets()`: which of the two a document takes |
| `web/app/lib/print/note-reasons.ts` | `noteSentence`: the sentence of every kind of note (was in the preview) |
| `layout/src/display/signs.ts` | `drawMissingSigns`: boxes and the note, at the end of `layoutText`, `layoutSheet`, `layoutSlides` |
| `layout/src/text/paragraph.ts`, `svg/render.ts`, `pdf/writer.ts` | Accents on accents (`rise`), control characters left out, the text of a glyph in the PDF |

## What was found on the way

- **A single stacked accent stopped everything.** The layout threw at a glyph above the baseline, as in "q̣́", so one such word left the whole text without a
  preview. It is drawn now.
- **An accent went along with plain letters.** A glyph has one text in a PDF. If "q̣́" came first, every later "q" was searched and copied as "q̣́". A letter now has its
  own text, and its accents theirs.
- **Every other text is laid out as before.** `LAYOUT_VERSION` is 10, but the glyphs of a text without such signs have not moved. The golden test of the
  table gives its old hash when the version is set back.

## A new font

Put the TrueType file and its licence into `web/public/fonts/<name>/`, the first eight digits of its hash in its name, and an entry into `own-fonts.json`. The check and
`web/tests/print-own-fonts.test.ts` say what is missing. The generic families all stand for the first entry; with a second one, `catalogueOf` needs to say which.

## For the preview (slice O)

- **Fonts:** `textSource` takes claudia's own when `session.fonts` is `null`, as it is in `DeviceComposesSession`. Nothing else is to be done, and the preview
  asks nothing about protocols. A source for sheets or slides of a device says `assets: ownPrintAssets`.
- **Language:** hide the choice where `assets.hyphenates` is `false`. `languages` is empty then, and there is no note about hyphenation.
- **Notes:** the signs come as a note like any other. The sentence for a font that isn't there still speaks of "this server", and so does the one for a preview that
  could not be made. No text of a device can bring up the first, as its style names no font.
- **Page view:** `usePageNumbers` takes its fonts from the source too.
- **The PDF's name and the exit record** are untouched.
- **Screen and paper differ much.** The editor draws 16.5 px with a line height of 1.75. The one style of a device says nothing, so the pages have 12 pt with the font's
  own line height (about 1.2) and no space between paragraphs. Lines break elsewhere, and paragraphs run into each other on paper. The style in `composes-window-state.ts` needs
  a size, a line height and a space. That is for slice O or the owner to settle.
- **The screen has only the Latin letters of Inter** (`latin-400.css`). "ž" or Cyrillic is drawn with a font of the computer there, and with Inter on paper.

## How the points of the plan are proven

| Point | Test |
| --- | --- |
| 6 · Nothing from outside the device | `web/tests/print-own-fonts.test.ts`: "lays out pages and writes the PDF with nothing but the files of the web build" (every other address fails, and what was asked for is compared); "are the starter fonts of the same name …"; "stop the build when one is damaged, missing or not pinned" |
| 7 · No sign goes missing silently | `layout/tests/signs.test.ts`: named once and in order, whole, up to twenty, from right to left, nothing unseen, in a presentation, in a picture, in a workbook; `print-own-fonts.test.ts`: "names the signs its fonts do not have, and the preview shows a box for each as the PDF does"; `print-note-reasons.test.ts` for both languages |
| Words in the PDF | `signs.test.ts`: "leave the rest to be printed, searched and copied" ("Grüße", "Žofie"), read by pdf.js; by hand with `pdftotext` |

## Assumptions

- What a style asks for (a serif, a typewriter font) is drawn in Inter on a device without a word about it, as no style there asks for anything yet.
- "Letters" is said of signs too, as in the agreed scenario.

## Not done

- File ▸ Print is not connected (slice O), so none of this was seen in a window yet.
- `pdftotext` puts the upper of two stacked accents before its letter; pdf.js reads it in order.
- Hebrew and Arabic words would stand in the wrong order in a line if a font had their letters. Inter has neither, so they are boxes with a note.

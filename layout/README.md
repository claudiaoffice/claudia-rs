# @claudia/layout

The page layout of the Claudia office suite: one deterministic TypeScript library that turns a document into pages
and pages into a PDF, the same byte for byte on every machine, browser and operating system (D901, D910).

It is written once and shared by the three apps. composes and creates use it for their print preview (File ▸ Print…,
D906, D918); computes prints through the same preview with an adapter of its own (D902, D1009).

## Parts

| Part | Module | What it does |
|---|---|---|
| Units | `units.ts` | Whole thousandths of a point (*mpt*), exact `mulDivRound`, CSS lengths and paper sizes to mpt |
| Fonts | `fonts/` | Reads sfnt tables; shapes and subsets with pinned HarfBuzz WebAssembly (D903); a `FontSet` of faces by SHA-256 and variation; CSS font matching over a catalogue (`FontResolver`, D905, D911) |
| Text | `text/` | A paragraph to lines (UAX #14 breaks, hyphenation by TeX's patterns, lines chosen for the whole paragraph by Knuth and Plass, alignment, justification); CSS to a paragraph style; boxes clipped at their border |
| Flow | `flow/` | Paper sizes, page geometry, pagination with orphans, widows, keep-with-next and collapsing margins (D909); tables between rows with the header repeated (`table.ts`, E9.32, D1213) |
| Display list | `display/` | Glyph runs, paths (colours, gradients), images and groups (clip rectangle or path, rotation, transform, opacity); deterministic trigonometry; shape outlines; a box and a note for every sign the font does not have (`signs.ts`, D3291) |
| SVG | `svg/` | Any SVG picture as display items: an XML reader of its own, styles, transforms, paths, gradients, clip paths, text in the server's fonts (D914) |
| Images | `image/` | PNG, JPEG, GIF and BMP decoders of its own |
| PDF | `pdf/writer.ts` | A PDF from a display list: embedded subset fonts (CID = GID, ToUnicode), images, gradients, clipping, transparency groups |
| Apps | `apps/objects.ts` | What the apps share: a floating object (text box, shape with its label, picture) drawn into a rectangle, the style sheet, page numbers |
| | `apps/composes.ts` | A composes text as the server sends it, to pages |
| | `apps/creates.ts` | A presentation as the server sends it, to pages: one slide to a page or handouts of 2, 3 (with lines), 4, 6 or 9 (D917) |
| | `apps/computes.ts` | A workbook to pages (D1009): every sheet cut by rows and columns at a chosen scale (fit to width, fit to one page, a percentage), rows and columns repeated on every page, gridlines, headings, purpose tints, pictures and charts cut with the page, a footer with the sheet's name and "n / N" (D1002–D1008); a chart tab as one page |

## Rules

- **Pure.** ES2022 only: no DOM, no Node API, no clock, no random numbers. `tsconfig.json` loads no type libraries,
  so using one does not compile. The caller fetches every byte and checks its hash.
- **Integers.** Every length is a whole number of mpt. `Math.sin`, `Math.cos`, `Math.atan2` and `Math.pow` are not
  used (their last digit differs between engines).
- **Versioned.** A display list carries `LAYOUT_VERSION` and the HarfBuzz build's id; a change to the output is a
  new version.

## Use

```ts
import { HarfBuzz, FontSet, FontResolver, Hyphenator, layoutText, writePdf } from '@claudia/layout'

const hb = await HarfBuzz.load({ shaping, subset }, sha256)  // the two wasm files; sha256: your hash function, checked against HARFBUZZ_PIN
const fonts = new FontSet(hb)
fonts.add(fontHash, fontBytes)                                // every face the document needs
const hyphenator = new Hyphenator(patternsHash, patternsText, exceptionsText)   // from GET /api/hyphenation
const pages = layoutText(textDocument, fonts, new FontResolver(catalogue), { hyphenator })
const pdf = writePdf(pages.list, fonts, id => imageBytes[id], { title, lang })
```

The web app's `app/lib/print/` shows the whole round trip: loading the fonts and the wasm, painting a page as
SVG, and printing.

## Develop

```sh
npm ci
npm test             # vitest; fetches the starter fonts into .fonts/ once (checked by SHA-256)
npm run typecheck    # the library and the tests
npm run docs         # TypeDoc into docs-build/
npm run coverage
```

The tests read every PDF back with pdf.js, compare image decoding against Pillow (`tests/images/expected.json`), and
compare the SVG drawings with librsvg's where `rsvg-convert` and `pdftoppm` are installed.
`scripts/copy-wasm.mjs DIR` copies the two pinned HarfBuzz files into an app (the web app runs it before `dev` and
`build`).

An app that links the library with `file:../layout` gets only a symlink from npm, not the library's dependencies.
`scripts/ensure-deps.mjs` installs them in `layout/node_modules` when they are missing or out of date (without the
development tools, unless they were there already). The web app runs it after `npm ci`/`npm install` and before
`dev` and `build`, so an existing checkout needs no reinstall.

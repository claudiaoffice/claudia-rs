# Penpot design files

`claudia.penpot` is the design system and screens of Claudia as one Penpot file (import it in Penpot). `generator/` builds it from the running web app (`node build.mjs out/full.penpot`; needs the server running for text measuring).

## Seeing the boards without Penpot

`generator/tools/render.py` draws the boards at the top of each page of a `.penpot` file, as one SVG per board and, if
asked, a PNG beside each. It draws what these files use and says what it skipped. From the repository's root:

```bash
python3 design/generator/tools/render.py design/claudia.penpot target/design-render --page "E16 Scrapbook"
```

writes the SVGs of one page into `target/design-render/<page>/` (`target/` is never committed). Leave out `--page` for
every page, or give it more than once. The SVGs need nothing but Python 3.

The PNGs need Playwright for Python and its Chromium, and the web app's fonts. With [uv](https://docs.astral.sh/uv/):

```bash
uv run --no-project --with playwright playwright install chromium
```

once (it downloads Chromium into Playwright's cache), then add `--png`:

```bash
uv run --no-project --with playwright python design/generator/tools/render.py design/claudia.penpot target/design-render --page "E16 Scrapbook" --png
```

Without uv, any Python with `pip install playwright` and `playwright install chromium` will do. The fonts are the
@fontsource packages in `web/node_modules`, which `npm ci` in `web/` installs; `--fonts` names another folder of them.
A font that is missing falls back to the browser's.

The `.penpot` files are kept in Git LFS: a checkout without `git lfs` has only pointers to them, and `git lfs pull`
fetches the files.



## Library of designs

The designs here are as of 2026-12-15 incomplete. Make it a practice to have one penpot file per epic. Insert a short note "what design is in what file" below.



### Foundations: claudia.penpot

Pages: Foundations, Icons, Components, Front page, Dialog components, Styles dialog



Additional stuff: Search & replace, **Workspace foundations**, **Workspace components**, **E6.31 Slides in computes** (the agreed designs of that story),
**Workflow components**, **E16 Corkboard**, **E16 Quiet mode**, **E16 Scrapbook** 
**AI provider components**, **E7.11 Server settings AI**, **E7.11 AI states**, **E7.11 Owners' consent**,
**E7.11 Chat panel** 



The file is hand-corrected in Penpot, so a rebuild never replaces it. Add new pages to it with`python3 generator/tools/extend.py out/full.penpot claudia.penpot out/new.penpot "Page" ...`: it only adds pages, components, text styles and tokens that the file lacks, and leaves everything else as it is.

The ids of the shapes come from the order they are made in, so whatever is new is built after everything that is already in the file, pages included. A new text style or radius would add a sample to Foundations (built first) and move every id after it: such tokens are listed in `LATER` (`src/tokens.mjs`) and shown on a page of their own instead.

### Font UI: claudia-fonts.penpot

`claudia-fonts.penpot` holds every font design of Claudia (E3.13, E3.3) and nothing else; `claudia.penpot` is not changed by it. Built by `node generator/build-fonts.mjs out/claudia-fonts.penpot` (from `generator/`, with the web app served at `CLAUDIA_URL`, default `http://127.0.0.1:8765/`, for measuring text; a static copy of `web/dist` is enough), then checked with `node tools/check.mjs out/claudia-fonts.penpot` (and `… render "<page>" out.png` to look at a page).
This file is not hand-corrected yet, so it can simply be built again; once it is, add pages with `tools/extend.py`.

Pages:

- **Fonts · Overview**: every design, the page it is on, its status and its decisions.
- **Fonts in the document (built)**: the notice on opening (D1051), Format ▸ Style ▸ Fonts… as an editor and as a
  viewer, Replace… (D1042, D1052–D1055); the mock-ups 3 and 10 they were built from.
- **Add font & Add to server (built)**: Add font… with the administrator's sign-in, Add to server… (D1056–D1059);
  the mock-up 9.
- **Server settings ▸ Fonts (built)**: the settings page and the check step of Add fonts… (slice f, D1041); the three
  screenshots of slice f; the mock-ups 1 and 2.
- **Get from a font source (agreed)**: E3.13 slice d (D1800–D1806), agreed 2026-12-01 and not built yet: the mock-up 11
  (Get and Get all N in Fonts…, while getting, failures, the history lines, Server settings ▸ Fonts with the switch,
  the space line and Remove collection…).
- **Earlier explorations**: the mock-ups 4 to 8 (not built: board 4's parts went other ways, 5–7 are the "three
  moments" of slice c, out of the g–k build, 8 waits for the owner) and the font banner (`requirements-01`,
  superseded by the notice, D1051).
- **Architecture**: the E3.13 diagrams (slices a + b, f, g–k, the importers' fonts) and E1 architecture 3 (its font
  banner superseded).
- **Fonts · Components**: Fonts / Status, May go, Verdict, Radio, Font notice, Design status, and the Button, Field,
  Icon, Grip, Dialog header, Check box and Input of the main file's library that the screens use.

### Epic E18: connection-indicator.penpot

`connection-indicator.penpot` holds the connection indicator in the top bar and the panel it opens (E18.3, Taiga task
1224), the dialog for several files of one document (E18.13, Taiga task 1212), and the screen for an open document whose file
is deleted or replaced (E18.13, Taiga task 1213), made of the same tokens and text
styles as `claudia.penpot`. It opens in the colour of composes. Built from `generator/` by
`CHROME_PATH=<a Chromium> node build-connection.mjs out/connection-indicator.penpot`, after `npm ci` there and in
`web/`; it needs no running web app. This file is not hand-corrected yet, so it can simply be built again.

Pages:

- **Connection indicator**: writing together, a short dropout, apart for longer, nobody else has it yet.
- **Components**: the indicator, a person, a device, the offline devices (folded, open), the bar "Not connected".
- **Lost file**: the file of an open document deleted, replaced by another file of it, and replaced by another document's.
- **Several files**: opening a document that has two files, once merging is built and until then; ten files, none used
  yet; ten files of which the person can open five (with M9).
- **Several files · Components**: the two ways on, a file in the list, a row of the front page, and the shared parts the
  page uses.

### Sharing: sharing.penpot

`sharing.penpot` holds inviting with a one-time code, sending a document to another device, and the devices one has met
as places on the front page (E18.14, Taiga story 1204), made of the same tokens and text styles as `claudia.penpot`.
The mocks are drawn in `doc/notes/mockups/e18-14/mocks.mjs`; the file is built from them, from `generator/`, by
`CHROME_PATH=<a Chromium> node build-sharing.mjs out/sharing.penpot`, after `npm ci` there and in `web/`; it needs no
running web app. This file is not hand-corrected yet, so it can simply be built again.

Pages:

- **Mock 1 · Share, with a one-time code**: inviting, the code, not opened yet, a new code, a name that is taken, a code
  used twice.
- **Mock 2 · Ben opens the document for the first time**: the link, code and password, a wrong, used or replaced code, a
  code used twice, and a document someone else has opened on this computer.
- **Mock 3 · Send Document…**: by address, to a known place, straight from inviting, waiting, and what can come of it.
- **Mock 4 · A document arrives**: while writing, on the front page, from a known place, accepted, taken back.
- **Mock 5 · Places on the front page**: one's own address, the places, name and address of a place, removing it,
  when it can't be reached or a different device answers, and one's own place without a network.
- **Components**: the button, the app icons, the line icons and the wordmark that the mocks use.

### Encrypted documents: sealed.penpot

`sealed.penpot` holds what a person sees of encrypted documents (E18.9, Taiga story 994), made of the same tokens and text
styles as `claudia.penpot`. The mocks are drawn in `doc/notes/mockups/e18-9/mocks.mjs`; the file is built from them, from
`generator/`, by `CHROME_PATH=<a Chromium> node build-sealed.mjs out/sealed.penpot`, after `npm ci` there and in `web/`; it
needs no running web app. This file is not hand-corrected yet, so it can simply be built again.

Pages:

- **Mock 1 · The recovery key**: shown once, Share once files are encrypted, making a new one.
- **Mock 2 · Unlock once, and Lock**: the menu, the front page unlocked and locked, someone else has unlocked it, a document
  from before.
- **Mock 3 · Changing and forgetting a password**: changing it, with and without the owner online, the recovery key, a new
  code, another device still open with the old password, changed twice.
- **Mock 4 · Changing what Ben may do, and removing him**: Share, the two questions, and what Ben sees.
- **Mock 5 · Only the current text**: reading along, nobody there to send the text, no text yet, a wrong text.
- **Components**: the button, the app icons, the line icons and the wordmark that the mocks use.

### Import and export: import-export.penpot

`import-export.penpot` holds what claudia says when something does not come along on import or export (E18.10, Taiga
story 995), made of the same tokens and text styles as `claudia.penpot`. The mocks are described in
`doc/notes/mockups/e18-10/mocks.mjs`; the file is built from them, from `generator/`, by
`CHROME_PATH=<a Chromium> node build-import-export.mjs out/import-export.penpot`, after `npm ci` there and in `web/`; it
needs no running web app. This file is not hand-corrected yet, so it can simply be built again.

Pages:

- **Mock 1 · Import: what won't come along**: two footnotes, a file with a lot in it, nothing lost, four files that can't
  be imported, and the import in the history.
- **Mock 2 · Export: what the file can't hold**: choosing a format, what the file can't hold, saved.
- **Components**: the button, the app icons, the line icons and the wordmark.

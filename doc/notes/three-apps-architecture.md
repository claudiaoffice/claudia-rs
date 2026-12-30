# Three apps on one core

Dec 29, 2026 · agreed by the owner on 2026-12-30 (D3300–D3305) · asked for by the owner as E18.6 was refined · leaves room for documents that mix text,
slides and sheets, which is an idea and not planned

**The goal.** composes, computes and creates run on the same device and the same core. Documents of all three can be created,
listed, opened, shared and sent. What the apps have in common, such as most of the File and Edit menus, styles and
objects, is built once. This note is about that foundation only: no slides to fill, no cells to calculate.

## What we found

**The core is ready for three apps.** The kernel knows no app: it keeps texts, lists of ids and registers by key. Syncing,
locks, undo, branches, people, the sealed file and the places between devices know none either.

**The front page and the menus are nearly ready.** The front page already offers several apps when the device names several. The menus of all three
come from one definition (`web/app/lib/menus.generated.ts`), and most shared entries have one implementation (`web/app/lib/menus/`). Of the 101 to 106 actions
each app has, 73 are the same in all three.

**What sits between them was built for composes.** It rests on these assumptions:

| Assumption | Where | How deep |
| --- | --- | --- |
| **Every document is a composes document** | The list (`web/document_list.rs`), sending (`web/device.rs`), the welcome, `snapshot`, and a new document's first text (`window/`) | Shallow: a constant or a fixed call in five places |
| **No document says which app it belongs to** | The creating step holds a name and a text. The cover has a field for the app (D3277), but no device writes covers yet | Small, but it is in the file |
| **A document is one text** | The document host: 10 of its files use `claudia-composes`, for typing, what a window shows, the history, carets and previews | Deep: this is the real work |
| **The one text needs no name** | Protocol 4 (`replace_text`, `look`, `text`, `paragraphs`) and carets and previews between devices | Deep: it is in two protocols |
| **Typing is the only way to change a document** | The document host has `replace_text` and nothing for any other command | A gap, not a mistake |
| **The device session is a composes session** | `DeviceComposesSession` in the web holds the link, people, history and sharing together with the text | Medium: it splits along its existing modules |
| **Creates and computes windows speak protocol 3** | `SlideWorkspace.vue` and `SheetWorkspace.vue` take protocol 3's session classes | Medium: composes had the same, solved by D3089 |

The first two are what you were afraid of. They are cheap to fix. The third and fourth cost more with every feature built on them.

## The idea

**A document is made of pieces: a text, a slide, a sheet.** Each kind of piece is some shared parts plus what only it has. An app is what a document starts as,
and the window it opens in. Today every document holds the pieces of one app; nothing below depends on that.

There are three kinds of code, and everything belongs to exactly one:

| Kind | Examples | Built |
| --- | --- | --- |
| **For every document** | Creating, opening, syncing, people, sharing, history, undo, import and export jobs, the window frame, the File menu | Once, and it never asks which app it is |
| **A shared part** | Text, styles and palette, lists and numbering, objects, tables, references, search | Once, for every kind of piece that has it |
| **One kind of piece** | composes: the body, sections, pages. creates: slides, layouts, templates. computes: sheets, cells, formulas, charts | In its engine and its view |

A shared part is the same slice through every layer: a crate, its rows in the protocol, and one module of the web session.
E18.4 then builds styles once, for all three.

"Piece" and "shared part" are working words. The glossary uses "part" for the sealed parts of a document, and the import code uses "piece", so both need
proper names, agreed with the owner, before they are in code.

```mermaid
flowchart LR
  subgraph all["For every document"]
    host["document host<br/>window frame, File menu"]
  end
  subgraph parts["Shared parts"]
    text[Text]
    styles["Styles<br/>E18.4"]
    objects["Objects<br/>E18.5"]
  end
  composes["composes<br/>body, sections, pages"] --> text & styles & objects
  creates["creates<br/>slides, layouts"] --> text & styles & objects
  computes["computes<br/>sheets, cells, formulas"] --> text & styles & objects
  text & styles & objects --> all
```

## The crates

```mermaid
flowchart TB
  server["claudia-server<br/>the device: hosts, windows, front page"]
  subgraph engines["engines: never use each other"]
    cc[claudia-composes]
    ce["claudia-computes (new)"]
    cr["claudia-creates (new)"]
  end
  subgraph shared["shared parts"]
    obj["claudia-objects (E18.5)"]
    sty["claudia-styles, claudia-numbering,<br/>claudia-fields, claudia-grid (E18.4)"]
    txt["claudia-text (new)"]
  end
  core["claudia-core"]
  server --> engines
  engines --> shared
  obj --> sty --> txt --> core
```

- The one-crate-per-shared-part rule was agreed on 2026-12-19 (Taiga #1146). The foundation builds only `claudia-text`; the others
  come with E18.4 and E18.5.
- `claudia-text` is mostly a move: `typing`, `anchor`, `session_stretch`, `paragraphs` and the words of `step_description` leave
  `claudia-composes`. `ExchangeText`, `ComposeView` and what the body is stay.
- `claudia-computes` and `claudia-creates` start tiny: what a new document holds, which is **nothing yet**. The first slide or sheet would be the first ordered list in
  stored documents, and how such lists merge is undecided (D3047, D3049). E18.6 and E18.7 settle that and then put one in.
- **Names in the file are declared once.** Each crate lists the property names of its texts, id lists and registers (`body`, `name`). They are in stored steps and
  share one namespace, so a test fails when two crates use the same one.
- Shared parts stand in three steps, since a text box has words and a look. `cargo xtask layering` already keeps engines apart;
  it gets the layers for shared parts, which engines may then use.

## The device

**The document host goes by what is in a document, never by its app.** It stays one type for all three:

- **A text is made together with what it belongs to, and starts with its first paragraph break,** as the body does (D3111). So an empty text box has a text, and
  paragraphs and styles have something to hang on. This settles the open point "A text without a paragraph break".
- **Whether a text is still there, the part says that its name belongs to.** The kernel can't: it keeps the characters of a removed text box. The body is always
  there once made; the text of a box is there as long as the box is. So nobody can type a composes text into a presentation, without the host knowing what a
  presentation is.
- **What a step did, the parts say too** (D3109). A step holds no name of its command, so each part reads from it what concerns its own names, and what nobody knows is `Other`.
  Today the history looks at the body only.
- A method this build lacks is refused already (D3128). One about a slide that isn't there is refused as not found.

**The app matters only when a document is created.** `apps.rs` in `claudia-server` says what a new one starts with, as `office_files/formats.rs` does for files:

```rust
/// What the creating step of a new, empty document of `app` puts in.
fn new_document(app: App) -> Primitives { match app { /* all three, or it does not compile */ } }
```

```mermaid
classDiagram
  class DocumentHost {
    texts shown, by window and TextId
    +replace_text(window, text, edit)
    +make(window, token, command)
    +attach() detach() tick() receive()
  }
  class Part {
    <<shared part or engine>>
    the property names it owns
    is this text there?
    what did this step do?
  }
  class Command {
    <<lowering function of a part or engine>>
    content to primitives and an answer, or a refusal
  }
  DocumentHost --> Part : asks by property name
  DocumentHost ..> Command : runs any
```

### What a document started as

**The cover says it, and nothing else does** (D3277). It is the one source that everybody has who can unlock the document, viewers too, who never get the steps.
While it is locked, a device shows what it wrote down from the cover the last time. A second source in the creating step could disagree with it.

- The device writes the first cover as it creates the document. Today it writes none. E18.9 builds that with part 4 of the encrypted file (Taiga #1226), and slice 1
  waits for it (the owner, 2026-12-29).
- **It is a hint, not a rule.** The front page shows it, and it picks the window that opens first. As the host never asks for it, a wrong one does no harm to
  the document: the window then shows that there is nothing of its kind in it. An owner may set the app as they may set the title, as D3277 has it.
- A document without a cover is a composes document, so today's documents stay readable.
- A first copy from another device shows the app of the offer until its user signs in, as it does the title.
- An app this version does not know should be listed, and opening it should say that a newer claudia is needed. For that the cover has to keep an unknown app as
  its number, as offers do (`OfferedApp`); today such a cover could not be read at all. Whoever writes a new cover over it writes the same
  number again, or the document would lose its kind. E18.9 builds this too (the owner, 2026-12-29).

### Texts have names

A document has many texts: composes' body, each text box, a slide's notes. The body is one of them: nothing may mean it by leaving the
name out. On the wire a `TextId` stands for the kernel's key of the text. Every request, event, caret and preview that concerns a text says
which. The shape was agreed on 2026-12-19: a place is `CharId | { head: TextId }`, and reads and events always carry the `TextId`.

- The host keeps what each window holds by window and text. For now a window holds every text of its document, so export and connecting again work as they do.
  Sending only the texts on screen can come later, when long presentations need it.
- There is still one typing session on a device at a time. It moves with the caret from one text to another, as it moves between paragraphs today.
- **Between devices**, a caret at the start of a text and a preview with nothing before it also need the text's name. That is format 2 of their bodies (D3175).
  E18.9 changes only what is around these bodies, so the two don't get in each other's way.

### One way for every command

Today only typing changes a document. Every other command (add a slide, set a style, move an object) would need its own way through six places.
Instead, the host gets one:

1. It checks that the person may edit, and ends their typing session, so that the command sees their words. Characters that the command names by
   the session's provisional ids get their real ones.
2. It runs the command's **lowering function**, which turns the document's content into primitives and an answer, or refuses. The function
   lives in its part's crate.
3. The kernel checks the locks, makes the step and stores it. If somebody holds the part, the refusal says who, as for typing.
4. The host's one finishing step tells windows, history and other devices (D3094).

A new command is then a lowering function, a row in the protocol table and its translation. This is the open point "Adding a command takes too
many places" (#1193, #1194). One gap in the kernel: a command that adds a thing and sets its properties in one step has to know the new
thing's id beforehand, and `Replica` does not tell it yet. One cost: a click on a style while typing ends the session, which is a claim and a release more.

## The web

```mermaid
flowchart TB
  frame["DocumentFrame, dialogs, File menu<br/>as today"] --> doc
  vt["text view<br/>composes"] & vs["slide view<br/>creates"] & vc["sheet view<br/>computes"] --> doc
  subgraph doc["What every window shares: DeviceDocumentSession"]
    base["link, people, sharing, history, files"]
    t["text module"]
    s["styles module (E18.4)"]
    o["objects module (E18.5)"]
    own["slides module, sheets module"]
  end
```

- **The modules are shared, and each window puts a thin session of its own on them.** `DeviceDocumentSession` is today's `DeviceComposesSession` without the text; most
  modules exist already (D3117). A window's session adds the modules it needs and works out the state its view draws, as composes does (D3089).
- **There is no one session object for all three,** because the views need different things under the same name: `selection` is a place in the text for composes and a
  list of objects for slides. Two views on one document could still share the modules.
- `ObjectsSession` (composes) and `SlideHost` (creates, computes) describe the same things twice; E18.5 makes them one.
- **Each module says which menu actions it does.** `BUILT_ACTIONS` was one list for composes until #1255. With one list per module, "All Styles…"
  works in all three apps on the day the styles module does it.
- **The welcome's `app` picks the window that opens.** Creates and computes first get a **plain window**: the frame with everything that is for every document, the menus
  of their app, and an empty page that says that slides or tables aren't in this build yet. What isn't built says so, as in composes (D3108).
- **The real views come with their stories,** slides with E18.6 and sheets with E18.7. They are written for protocol 3's sessions, named in about 18 and 24 files.
- D3089 and D3108 hold for all three apps, as the owner agreed on 2026-12-30. The menus go on following the context by their rules; "not built" never hides or
  greys an entry.
- **Menus follow the view shown.** With one app per document that is the menu of its app, as today.
- **Shared menu entries stay shared.** File, Undo, clipboard, objects, lists and references already have one implementation. Only the three
  `Insert ▸ Shape` entries are written once per window; they move to the shared ones.

## What a person can do afterwards

Ana chooses *Text*, *Table* or *Slides* for a new document. It is on the front page with its kind. She shares it with Ben, or sends it to his
device, and it opens there in a window of its app. Both see who is here and the history. The menus are there; what isn't built says so. Slides and sheets come with their
stories. In composes nothing has changed.

## Room for mixed documents

The owner's idea of 2026-12-29, for later if at all: one UI, and documents that mix text, slides and sheets. Computes does a little of it: in the designs of E6.31 its
documents hold sheets and slides in one strip of tabs.

| Step | What a person sees | With this architecture |
| --- | --- | --- |
| Side by side | Text, sheets and slides as tabs of one document | Fits: a document is a list of pieces already |
| Shown elsewhere | A range or a chart of a sheet, live in the text or on a slide | Fits, once references between pieces are built |
| Blended | A sheet one can work in, in the middle of a page | Page layout, focus, keys and printing have to be thought through first |

**What keeps the door open,** and is needed anyway: the host never asks for the app, texts have names, names in the file are declared once, and the web's modules are shared.
What describes a whole document for one app (`AppState`, `ComposeView`) can become a list of pieces when it is needed: the first is in no file and no window asks for it, the
second has a version and is made anew all the time.

**What we don't do for it:** no plug-in system for kinds of content, no engine that uses another (a layer above them would combine pieces), and nothing a person sees.

**What only the owner can answer, when the time comes:** Do menus change with what one clicks? What does an export to Word or Excel hold? And is one document the
goal, or several that are linked? In one mixed document everyone can see the sheet behind the chart; linked documents could each have readers of their own.

## The slices

| # | Slice | What a person notices | Touches |
| --- | --- | --- | --- |
| 1 | **A document knows its app.** The cover, `app` in the hello, `apps.rs`, the two small engines, list, sending, welcome; the host refuses typing where there is no body | Slides and tables can be created, listed and sent; opening one says that it isn't built yet | device, protocol |
| 2 | **What every window shares.** `DeviceDocumentSession`, menu actions per module, the plain window | They open, with frame, menus, sharing, people and history | web |
| 3 | **Texts have names.** `claudia-text`, `TextId` in both protocols, the host asks the parts | Nothing: composes works as before | device, both protocols, web text view |
| later | **One way for every command,** with the first command that needs it: *New Slide* in E18.6, or a style in E18.4 | That command | device, web |
| later | **The views** of slides (E18.6) and sheets (E18.7) | Slides, sheets | web |

Slices 1 to 3 are the foundation. Slice 3 brings nothing visible, but E18.4, E18.5 and E18.6 all wait on it, and it gets dearer with each feature. The way for commands is
only designed here: with no command to run it would be code nobody uses.

**Beside other work.** E18.9 is changing the kernel's storage and many of the device's tests, and it owns the cover. So slice 1 waits for part 4 of #1226, which brings the first cover. Slice 2
can start once the owner says that coding starts. Slice 3 follows once E18.9's openings are merged.

## What we decided against

- **A document host per app** (`DocumentHost<Composes>`, …). The host is almost all about syncing, locks and people, so three types would
  share everything but the names, and every caller would have to ask which one it has.
- **An app as a plug-in behind a trait object.** claudia has three apps. With a plain `match` the compiler names every place that forgot one.
- **One big crate for everything shared.** The owner decided for one crate per part on 2026-12-19.
- **Hiding or greying menu entries because they aren't built yet.** The menus follow the context and nothing else (D3108).
- **A profile for each app that says which parts and methods it has.** The host would then go by the app. What is in the document answers the same question.

**Second opinions (Fable, two reviews).** The first asked for the cover as the only source and for answers from commands. The second found that the kernel can't say whether a
text is still there, that the first slide would be a stored list, and that one session object can't serve three windows. It also cut the lists of pieces and the port of
the two views from the foundation. All of that is taken over. Three points are ours:

- *Slice 3 stays in the foundation.* The first review would wait for a second text. E18.4, E18.5 and E18.6 could then each start by building it. A test with two texts
  in one document stands in for the second text.
- *A plain window with frame and menus,* where the second review would show only a page that says "not built". It shows that the shared menus and dialogs work in all three.
- *Steps get no name of their command.* The review would ask E18.9 about it. D3109 has settled that a description is read from the step.

## Left open, on purpose

- How a window is told of changes to things that are no text (a style, an object, the order of slides). Text compares what a window holds with what it should
  show. Whether that carries over is decided with the first such part, E18.4.
- How the order of slides, sheets and styles merges (D3047, D3049). The foundation stores no list; the first story that does has to settle it.
- What the view for viewers holds of a slide or a sheet.
- Where the menu definition lives. `menus.generated.ts` is made by a script in the Python repository, which is read only. It has all three menus, so the foundation
  needs no change; the first new menu entry needs the script here.

## The decisions behind it

1. A document is made of pieces; three kinds of code (the rule above). The host goes by what is in a document, never by its app. The owner agreed on 2026-12-30: D3300.
2. The cover alone says what a document started as; no cover means composes. The owner agreed on 2026-12-30: D3301. That it keeps an app it doesn't know as a number
   and passes it on, the owner agreed on 2026-12-29: D3277.
3. `TextId` in protocol 4 and between devices, the body being one text among others. The owner agreed on 2026-12-30: D3302, which replaces parts of D3122 and D3175.
4. Every text is made with its first paragraph break. The part that owns a name says whether the text is there and what a step did to it. The owner agreed on 2026-12-30: D3303.
5. One way for every command, by lowering functions, built with the first command that needs it. The owner agreed on 2026-12-30: D3304.
6. In the web shared modules, each with its menu actions, and a thin session per window. The owner agreed on 2026-12-30: D3305.
7. D3089 and D3108 for all three apps. The owner agreed to both on 2026-12-30.

Two things were agreed on 2026-12-19 already, in Taiga only: one crate per shared part (#1146) and the shape of a place in a text (#1154). They are in D3300 and D3302.

They take the block D3300–D3319. The work is E18.15 (Taiga #1253), before E18.4 to E18.7.

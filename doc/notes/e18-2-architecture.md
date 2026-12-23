# E18.2: typing in the real composes window, with history

Dec 23, 2026 · agreed with the owner

The story: Ana starts claudia, creates a text on the front page, lands in the composes window as it is designed in
`web/`, types, and sees her text on the page and in History & Chat. The scenarios are in
`doc/specs/e18-2/typing-with-history.feature`.

Agreed with the owner on 2026-12-23: the name Ana types is the name in the history; the history gets one line per
step; the document keeps the name she types.

## What goes where

```mermaid
classDiagram
  direction LR
  class ComposesComponents["web: TextWorkspace, DocumentFrame, SidePanel, TextEditor"]
  class ComposesWindowSession["web: ComposesWindowSession (interface)"]
  class DeviceComposesSession["web: DeviceComposesSession (protocol 4)"]
  class TextView["web: TextView (exists)"]
  class ParagraphPlaces["web: ParagraphPlaces"]
  class HistoryLog["web: HistoryLog"]
  class window["claudia-server: window"]
  class DocumentHost["claudia-server: DocumentHost"]
  class StepDescription["claudia-composes: StepDescription"]
  ComposesComponents --> ComposesWindowSession : talk only to
  DeviceComposesSession ..|> ComposesWindowSession
  DeviceComposesSession *-- TextView
  DeviceComposesSession *-- ParagraphPlaces
  DeviceComposesSession *-- HistoryLog
  DeviceComposesSession --> window : protocol 4
  window --> DocumentHost : channels (D3092)
  DocumentHost --> StepDescription : describes each step
```

### 1. The composes window (web, the largest part)

- **An interface between the components and the session.** Today the components are typed on protocol 3's
  `TextSession`. They get an interface in a module of its own, and `DeviceComposesSession` implements it on protocol 4.
  Nothing of protocol 3 is reused.
- **What isn't built says so.** Any other command shows the window's existing notice, "This is not in this build yet".
  Nothing is greyed out.
- **`ParagraphPlaces`** is the only place that turns the editor's places (paragraph and offset) into the text view's
  characters and back. It gives each paragraph a key that stays the same when the core names it; without that, the
  caret would be lost after Enter. The caret itself is kept once, in `TextView`.
- **The bare window goes.** `DeviceComposesWindow` and `DeviceTextView` are removed. What they show (the connection, the
  bars, who is here, others' carets, held words and previews) moves into the real window, and the scenarios of
  `doc/specs/p2p-cut` must pass there.

### 2. The history (core and web)

- **`StepDescription`, in `claudia-composes`,** says what a step did, from the step itself and the text: typed,
  deleted, replaced, new paragraph, joined paragraphs, created. It carries at most 40 characters of the words, as the
  predecessor's history did.
- **The document host** answers `log` with the steps, and sends each window a `command` event for each new one. A step
  that waits behind someone's lock gets its line when it is applied.
- **The web** turns the description into words, so the line can be translated.

### 3. Names, and the list on the front page (core)

- **The document's name** is stored in the document, by its creating step, so it travels with it. Two documents may
  have the same name; the id still tells them apart.
- **The author's name** is kept beside the document on this device, next to the author id (D3082), and shown in the
  history and to others. The setting `author_name` stays as the fallback for documents that have none. The name is not
  written into the document yet: that is permanent, and belongs to Taiga #1081.
- **`GET /api/docs`** lists this device's documents: id, name, app, when changed, how many windows. The front page asks
  for it already. Without an answer it doesn't know that this is composes, so at the plain address
  (`http://127.0.0.1:8765`) "Create document" asks for a kind that it doesn't offer. The route refuses requests from
  other web pages, and names never reach the log.

### 4. Starting claudia

`cargo run` starts it with no flags: the system's data folder and the web build of the checkout (Taiga #1136).

## Seams that change

| Seam | Change | Decisions it touches |
| ---- | ------ | -------------------- |
| Protocol 4, `hello` | A `name` for the document when creating | D3105 |
| Protocol 4, `welcome` | `user` is the name typed when creating; `name` is new beside the id in `doc` | D3105 |
| Protocol 4, `log` and `command` | `label` and `summary`, two English strings, become one typed description | D3011 |
| HTTP | `GET /api/docs`, new | D3101 |
| Document file | The creating step also sets the document's name | D3111 |
| Settings | Default idle time of a lock session: 2 s instead of 5 s | D3028, D3085 |
| Command line | `--data` and `--web` become optional | D3084 |

The peer protocol does not change.

## Order of the work

Each slice is a pull request that can be tried in the browser.

1. **Start and create:** no flags, the list, both names. Ana still lands in the bare window, now with her names.
2. **The real window:** she types in the composes UI. The bare window goes.
3. **The history:** her typing shows up in History & Chat.

## Assumptions

- One device has one author per document (D3082). Whoever opens the document again on this device is still Ana,
  whatever name they type.
- The password's rules are not checked, and it is not stored.
- The style bar shows one built-in style, body text, until styles are built.
- Undo is not part of this story: Ctrl+Z says it is not in this build yet.

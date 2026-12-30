# The Linux desktop client

Dec 30, 2026 · agreed by the owner on 2026-12-30 (D3320–D3325) · E18.12 (Taiga #997) · rests on the
trial of 2026-12-30, `spikes/linux-client`

**The goal.** claudia is a program of the GNOME desktop: composes, computes and creates each have their icon and their windows, with
GNOME's header bar, menus and file dialogs. The document inside is the web UI, the same as in the browser. There is no server to start, find or stop:
the program is the device.

**Not in this story:** macOS and Windows, packages and updates, printing, and removing Python. The scenarios are in
`doc/specs/e18-12/linux-client.feature`.

## The idea

**The desktop client is a frame. It knows windows and files, and neither documents nor what the menus hold.** Three rules follow:

1. **One program.** The Rust core runs inside the GTK program. One claudia serves all three apps, and starting it again hands over to the one
   that runs.
2. **The page says what the menus hold.** It sends the finished menu bar, with words, keys, ticks and what is greyed, and the client draws it. So a new entry
   or a translation reaches the client without a line of Rust, and the two clients' menus cannot diverge.
3. **What a browser does by itself, the client does with GNOME's means.** The page picks a file, saves one or follows a link as it does in a browser. WebKit
   asks the client, and the client shows GNOME's dialog.

```mermaid
flowchart TB
  subgraph process["one program: claudia-linux"]
    subgraph gtk["GTK thread"]
      app["application<br/>one per person"] --> w1["composes window"] & w2["computes window"] & w3["creates window"]
    end
    core["core, on threads of its own<br/>claudia-server as a library"]
    app -- "start, stop" --> core
  end
  w1 & w2 & w3 -- "page and documents<br/>http and WebSocket, 127.0.0.1" --> core
  w1 & w2 & w3 -. "contract 2: menus, actions" .- page["web UI, as in the browser"]
```

## What we learned from the Python clients

| Do again | Avoid |
| --- | --- |
| One program with three identities | A server as a program of its own: finding, owning and stopping it, and its port, caused trouble again and again |
| One menu definition; the page decides what fits | A client that builds the menus itself from a copy of the definition, with translations of its own |
| A versioned contract between page and client | Messages for what the web view can do: files went through it in pieces of 36 kB |
| Strict limits on where the page may go | Showing the web UI of before the update, from WebKit's cache |
| GNOME's own file dialogs | GTK tests that skip themselves when GTK is missing |
| | Input methods, Wayland and the screen reader left to the end |

## What a person sees

**Windows.** A window belongs to one app for as long as it is open, with that app's icon and colour. It shows the app's front page or one document, as a browser
tab does, and the document's name is its title. The front page lists the documents of its app only. Starting an app again opens another
window. When slides arrive from Ben while Ana is in composes, "Open…" opens a window of creates.

**Menus** are a row in the header bar. They follow the context as designed: entries come and go, and "not built" greys nothing (D3108).
When the window is too narrow for them, they fold into one button.

**Native or claudia's design?** The glossary draws the line already, and the client keeps to it:

| Drawn by GNOME | Drawn by the page, as in the browser |
| --- | --- |
| Window, header bar, menus | The document, its toolbar and panels |
| Choosing a file, saving one | Share, Send, Export, Styles and every other dialog about a document |
| "claudia could not start", loading, "claudia is still running" | Context menus, which belong to a place in the document |

**Closing and quitting.** claudia runs on when the last window is closed, so that others still get what Ana wrote, and she gets theirs. D3091 keeps documents open without a
window while the program runs; that the program itself runs on is new. The first time after each start, a notification says so and offers **Quit**. *File ▸ Quit* ends claudia, and so
does logging out. Ana comes back by starting any of the three apps. **The price:** once the notification is gone, GNOME shows nowhere that claudia is running.

**When it cannot start,** a window says why in plain words: another claudia uses the folder or the port, or the documents cannot be read. If the core
ends by itself later on, the windows say that too, and offer to start it again.

## What goes where

```mermaid
classDiagram
  direction LR
  class application {
    one per person, second start hands over
    opens windows, runs on, quits
  }
  class window {
    app id, title, header bar
    loading, failure
  }
  class menu_bar {
    from the page's message to a GTK menu
  }
  class page {
    the web view and its limits
    files, saving, links
  }
  class RunningProgram {
    <<claudia-server>>
    +start(CommandLine) address
    +ended() why
    +stop()
  }
  class desktop {
    <<claudia-protocol>>
    the messages of contract 2
  }
  application --> RunningProgram
  application --> window
  window --> menu_bar
  window --> page
  page ..> desktop
  menu_bar ..> desktop
```

- **`claudia-linux` is a new crate** with the binary `claudia-linux`, in a new top layer "desktop clients" that may use *host* and *protocol*. D3080 says that nothing
  depends on `claudia-server`; that becomes "nothing but the desktop clients". The binary `claudia` stays, for the browser, the tests and later the relay.
- **`claudia-server` gets one public way to run inside another program:** `RunningProgram`. It starts, tells its address once it listens, says when it has ended and why, and stops cleanly. The binary `claudia` uses the
  same one, so there are not two ways to start. Today only `run` puts the parts together, and the limit on open files is private. Logging, signals and where the web UI
  lies stay with each binary.
- **Stopping never blocks the windows.** They close at once, and the program ends when the core has closed its documents (about two seconds in the trial), or after a time limit. What a
  cut-off stop leaves, the next start recovers, as after a crash.
- **`claudia-protocol` gets the contract's messages** as Rust types. Schema and TypeScript come from them as for protocol 4 (D3014, D3015). A macOS or Windows client
  uses the same.
- **Outside Linux the crate is empty,** so the gate still runs on Windows. On Linux, building the whole workspace needs GTK's packages. `cargo run` and
  `cargo build --bin claudia` don't.

### Contract 2

Contract 1 has 19 kinds of messages. Contract 2 has eight:

| Message | From | Says |
| --- | --- | --- |
| `hello` | page | its contract, its language, and whether it shows the front page or a document |
| `welcome` | client | the window's app |
| `menu_bar` | page | the menu bar as it is now: for each entry its action, words, key and tick, whether it is greyed, and whether the client carries it out |
| `action` | client | an entry was chosen |
| `menu_opened` | client | a menu was opened; the page may have something to say about it, as it does in the browser |
| `open_window` | page | show this document in a window of another app |
| `file_dropped` | client | a file was dropped on the window |
| `file_saved` | client | what became of a file: saved and where, cancelled, or failed and why |

- **`menu_bar` goes out only when it has changed,** at most once per frame. Moving the caret can change it, so slice 2 measures it while typing and sends single menus if the whole
  bar is too much. An open menu keeps what it shows and takes the latest state when it closes. The page judges each action again when it runs, as today.
- **The client carries out four things itself,** and the page marks which entries those are: copy, cut and paste, which a page may not do from outside a click, and Quit.
- **Every entry needs an action id.** A few have none today, such as the ways to wrap text around a picture.
- **Keys go to the page,** which has their rules. The menu only shows them. The client keeps Ctrl+Q, and F10 and Alt, which lead to the menus.
- **One difference from the browser:** there a click on a greyed entry says why it is greyed. A GTK menu can't be clicked there.
- **Dropped:** the server list and connecting to one (there is no server), the setup code, signing (the core does it), and files in pieces.
- The window's title is the page's title, which already names the document.
- **The client has a few words of its own:** starting, failing, going on, saving. It follows the page's language, and the system's until a page has loaded.

### Files

Tried on 2026-12-30 (`spikes/linux-client/examples/files.rs`). When something outside the page starts it, the page's own file field still makes WebKit ask the client for a file, and
its download link makes WebKit ask where to save, even seconds later, as when an export has to be made first. The client may take its time to answer, as a dialog needs. So files
no longer go through the contract, only what became of them:

- **Choosing.** WebKit passes on only the media types a field accepts, not endings such as `.docx`, so the page's lists have to name both.
- **Saving.** The page would not learn that Ana cancelled, and the export dialog would say "Saved". `file_saved` tells it. It names the download by its address, which both sides know.
- **Dropping.** WebKitGTK doesn't give the page a file dropped from the file manager (D505 of the Python version). The window takes it, sends `file_dropped`, the page opens its file field,
  and the client answers WebKit with that file instead of a dialog. The parts are tried, the whole is not.
- **What goes:** *Insert ▸ Image* could keep a link to the file's path in the Python version. A page never learns a path. Whether claudia wants such links is a question for E18.5.

### Where things are kept

| What | Where |
| --- | --- |
| Documents, the device's data | As for `claudia` (D3096, D3222): the same documents, whichever one runs |
| What the page keeps: name, dark mode, language, Mine | `web-view/` in the data folder. It belongs to the address, so the port stays 8765 |
| WebKit's cache | Not needed: the core will say `no-store` for the web UI, as it does for exports. "Ask first" is not enough, since files in a package can have an older date than those they replace |

### Limits on the page

It goes nowhere but to the core's own address. Links elsewhere open in the browser. Camera, microphone, location and notifications are refused. Developer tools exist
in debug builds only. If the page's process crashes, the window says so and loads it anew; words that had not reached the core are lost.

## What the web UI has to change

- Contract 2 instead of 1. For a document, `menu_bar` is made from what `MenuBar.vue` draws. The front page has no menu bar: it gets a short one
  (New, Open, Import, Dark Mode, language, About, Quit), which the clients used to draw by themselves.
- The front page stops asking for `/api/presence`, which only the Python server had.
- "Nothing opened yet **from this browser**" and "On this **server**" get words that are right in both clients.
- **A bug, in the browser too:** "Mine · opened before" stays empty on a claudia device. `openHere` in `document-form.ts` never tells the list what was opened.

## Testing

- **Without a screen:** what turns messages into menus, where the page may go, which id a window has. This is most of the code, kept free of GTK.
- **With GTK, on every push:** the program itself in a headless Wayland session, driven through WebKit's own WebDriver: start, write, menu, second start, close, quit.
  Slice 1 found that it can: it starts our program, reads the page and runs script in it. It can't press keys or click (WebKit has not built that for GTK 4), and
  what the page keeps lasts only as long as the driver. So keys, and what is there after a restart, are also tried by hand. These tests have a CI job of their own, which
  fails without GTK; the gate leaves them out, as it does LibreOffice's.
- **By hand, within the slice that brings it:** an input method, the Orca screen reader, 125 and 150 % scaling. Whether Orca reads an entry's key in GTK 4.14 is not known.
- The scenarios of the documents stay in the browser tests. They are the same page.

**Oldest system:** Ubuntu 24.04 (GTK 4.14, libadwaita 1.5). CI's usual machine has 26.04, so the client gets a job on 24.04 too. The trial ran on 26.04 only. On X11 everything should work, but the three apps
share one icon.

**The dependency audit** needs exceptions for three crates that GTK's Rust libraries bring in a second version: `system-deps`, `windows-link` and `windows-sys`.

## The slices

| # | Slice | What a person notices | Needs |
| --- | --- | --- | --- |
| 1 | **composes in a window of its own** | Start from GNOME, write, close, come back; a clear word when it can't start | – |
| 2 | **GNOME's menus** | The menus in the header bar, following the context | 1 |
| 3 | **GNOME's file dialogs** | Import, export, dropping a file on the window | 2 |
| 4 | **claudia goes on running** | Others get the changes after the last window is closed; Quit | 2, for *File ▸ Quit* |
| 5 | **computes and creates** | Three icons, each with its windows, and `open_window` | 2, and slices 1 and 2 of E18.15 |

Slice 1 is the largest. What nobody sees goes first, in a pull request of its own: `RunningProgram`, `no-store`, the front page's leftovers.
Until slice 2, the page draws its own menu bar in the window. Until slice 4, claudia ends with its last window. Input methods, Orca and scaling are tried in
slice 1 for typing and in slice 2 for the menus.

## What we decided against

- **A fully native client.** The owner chose the native frame on 2026-12-30: all three editors would have to be built and kept up twice.
- **A core as a program of its own beside the client.** It could outlive the client, but who starts, stops and updates it was the Python clients' main trouble.
- **Three programs, one per app.** Only one program may use the data folder (D3084).
- **A tray icon.** GNOME has none without an extension.
- **Ending with the last window.** Simpler and easier to see through. But then Ben gets Ana's last paragraph only when she next opens claudia.
- **The client knowing the menu definition.** The trial did that. It needs the rules' results from the page anyway, and its own translations.

**Second opinion (Fable, 2026-12-30).** It found that saving could not tell the page of a cancel, that a dropped file had no way in, that the front page has no menu bar to send, that
the client carries out some entries itself, that stopping would have frozen the windows, and that nothing shows a claudia without windows. All of that is worked in.

## Left open, on purpose

- **Other people with an account on this computer.** Any of them can reach claudia's port, see the list of documents and the device's places, though not open a document without name and
  password. And while Ana's claudia runs, Ben's can't start on the same computer, as the port is taken. Proposed as a story of its own, before the first release.
- **Updating while claudia runs without a window.** The old one would take the next start, and show the new web UI on the old core. The story on packages has to end it first.
- **Opening a `.claudia` file from GNOME's file manager.** It needs the package's file types. For the story on packages.
- **Starting with the computer.** Useful for passing changes on; for later.
- **Printing** comes with its own work in E18.10. Then the client needs a way to GNOME's print dialog. Until then Print says that it is not in this build.
- **The program's name in packages.** Whether `claudia-linux` is installed as `claudia` is for the story on packages.

## The decisions behind it

1. The page says what the menus hold, and the client draws them: D3320.
2. One program with the core inside, for all three apps: D3321, which replaces part of D3080.
3. claudia runs on after its last window, until the person quits: D3322.
4. Dialogs about a document stay in claudia's design: D3323.
5. A window belongs to one app: D3324.
6. Ubuntu 24.04 is the oldest system: D3325.

The owner agreed to all of them on 2026-12-30. They take the block D3320–D3339.

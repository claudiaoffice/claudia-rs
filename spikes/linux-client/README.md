# linux-client

A throwaway trial for E18.12, built on 2026-12-30: can one GTK program hold the Rust core and show composes, computes and
creates around the web UI? Nothing here is meant to be kept; the coding standards do not apply.

![Typing in the trial](pictures/typing.png)

## Try it

```sh
sudo apt install pkg-config libgtk-4-dev libadwaita-1-dev libwebkitgtk-6.0-dev
(cd ../../web && npm ci && npm run build)
cargo run -- --app composes      # or computes, creates; a second start hands over to the first
```

It keeps its documents in `~/.local/share/claudia-trial`, apart from your own, and serves on port 8795. It connects to no
other device. The dock shows the apps' icons only once `de.claudiaoffice.trial.<app>.desktop` files are installed.

`node menus.mjs` writes `src/menus.json` anew from the web UI's menu definition.

## What it found

Tried in a headless GNOME Shell 50 on Wayland (Ubuntu 26.04, WebKitGTK 2.52.6), driven by a virtual keyboard and pointer.

| Question | Answer |
| --- | --- |
| Can the core run inside the GTK program? | Yes, on a thread of its own. `Program::start` and `Program::serve` are enough for the trial |
| Does a second start hand over to the first? | Yes, through `GApplication`; it opens a window of the app asked for |
| Can one process have three apps in the dock? | Yes: `WaylandToplevel::set_application_id`, set when the window is **mapped**. Set at `realize`, GTK's own id wins. GNOME then matched each window to its own launcher |
| Does it stop cleanly? | Yes, on SIGTERM and when the last window closes: about 2 seconds, and words typed just before closing were there after a restart |
| Do the native menus work? | Yes, with the shell contract the web UI still has. The page says what fits, and its own menu bar is hidden |
| Do ü, ß, dead keys, € and pasted Japanese arrive? | Yes, with a German keyboard layout. Paste from the native menu works, and typing goes on in the text |
| Can the page's own file field and download link be used? | Yes (`examples/files.rs`): started from outside the page, WebKit asks the program for the file and where to save, also seconds later. It passes on media types only, not endings such as `.docx` |
| Does gtk-rs work under `unsafe_code = "forbid"`? | Yes, a subclass with an XML layout too (`examples/subclass.rs`) |
| Do the dependencies pass `cargo deny`? | The licences do. Three crates come in two versions: `system-deps`, `windows-link`, `windows-sys`. They need exceptions |

## What it showed for the real client

- **The web view shows an old web app after an update.** The core sends no `Cache-Control`, so WebKit went on showing a build
  ten days old. The trial empties the cache at each start; the core should send `no-store` for the web UI.
- **The view is black or blank until the page has loaded.** The real client shows a loading page of its own.
- **The page still opens `/api/presence`,** which the Rust core does not have, and tries again and again: in a desktop client
  only, a leftover of the Python server.
- **The window needs the document's name in its title.** The trial shows the app's name only.
- **The front page still speaks of a browser and a server** ("Nothing opened yet from this browser", "On this server").
- `Program`'s own start code, with the limit on open files and the listener for other devices, is private: the client needs one
  public way to start.

## Not tried

An input method for Chinese or Japanese (only pasting), the Orca screen reader, fractional scaling, file dialogs, printing,
dropping files, X11, an installed package, opening a document in a window of its own, and how fast it is: the computer was
busy, and this was a debug build.

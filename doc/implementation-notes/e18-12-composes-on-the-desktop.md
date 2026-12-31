# E18.12 · composes is a program of my desktop

Taiga #1259, the first slice of `doc/notes/e18-12-architecture.md` (D3320 to D3325). composes opens in a GNOME window of its own, with claudia's core
in the same program.

| Item | Where | What it is |
| --- | --- | --- |
| `RunningProgram`, `ProgramStop` | `claudia-server`, `program::running_program` | The core inside another program: start, address, end, stop. The binary `claudia` uses it too |
| `never_kept` | `claudia-server`, `web` | `no-store` for the web build |
| `App`, `CommandLine`, `Words` | `claudia-linux` | Ids and titles; what it is started with; the client's own words, English and German |
| `Phase` | `claudia-linux`, `phase` | When the core starts and stops, and what the windows show meanwhile |
| `destination::of` | `claudia-linux`, `destination` | Where the page may go |
| `Shell`, `Window`, `Core` | `claudia-linux`, `shell` | GTK: carries out what the others decide |
| `install.sh` | `crates/claudia-linux/desktop` | Puts the icon among the person's programs, until there is a package |
| `apparmor` | `crates/claudia-linux/desktop` | The profile that lets WebKit's sandbox work on Ubuntu 24.04 |

## Trying it

It needs `pkg-config libgtk-4-dev libadwaita-1-dev libwebkitgtk-6.0-dev`, and the web build as `cargo run` does.

```bash
cargo build --release --bin claudia-linux
```

```bash
crates/claudia-linux/desktop/install.sh
```

It works with the person's own documents. `install.sh remove` takes the icon away again.

**On Ubuntu 24.04** it needs an AppArmor profile besides. The system denies user namespaces to programs without one, WebKit's sandbox needs them, and without
the sandbox WebKit ends the program at the first page. `install.sh` says so and gives the two commands, which need an administrator. Later systems
have a profile for the sandbox itself. The sandbox stays on everywhere.

## How it works

- **One claudia.** The application's id is `de.claudiaoffice.claudia`. A second start hands its command line over, and only `--app` counts then. Each window says
  its own id (`de.claudiaoffice.composes`), by which GNOME finds the icon.
- **`RunningProgram` needs no runtime of the caller's.** It has a thread for tokio, and GTK's main loop waits for the start and the end. Dropping it stops it.
- **The window opens at once** and says that claudia is starting. The page takes its place when it has loaded.
- **Stopping.** The last window closes at once, and the program ends when the core has. After ten seconds it ends all the same; the next start recovers, as after a
  crash. An app started while the core still stops gets a window, and the core starts again once the folder is free.
- **Ctrl+Q, Ctrl-C and SIGTERM** close all windows; the rest follows from that.
- **What the page keeps** is in `web-view/kept` in the data folder. It belongs to the address, so to port 8765.
- **Links** open in the browser, but only when the person clicked: no document opens a page by itself.
- **Steering the program** (`CLAUDIA_AUTOMATION`) works in debug builds only, as whoever steers a window reads what is in it.

## Assumptions and limits

- Slices 2 to 5 are not here: the page draws its own menus, claudia ends with its last window, and `--app computes` or `creates` opens that app's front page without an
  icon of its own.
- Files are WebKit's defaults until slice 3: its own file dialog, and saving into the downloads folder without asking.
- WebKit's menu is offered only in fields. Elsewhere it would offer to go back and to reload.
- On X11 the window has the program's id, and so no icon of composes.

## Dependencies

`gtk4`, `libadwaita`, `webkit6`, `gio`, `glib-unix` and `gdk4-wayland` (MIT, the GNOME project's own Rust libraries, maintained) are what GTK is used with from
Rust. The alternative was a toolkit of Rust's own, without GNOME's look and without its web view. Two build tools come in a second version (`deny.toml`).

## Tests

- `running_program.rs`: started and stopped without a runtime; a second one; a port that is taken; why it ended by itself.
- In `claudia-linux`, without a screen: phases, destinations, words, ids.
- `tests/journey`: the program itself, steered by WebKit's driver, in the CI job `linux-client` on Ubuntu 24.04 and the newest runner. WebKit's driver can't press keys
  or click in GTK 4, so the journeys act by script.
- `start-and-create.spec.ts`: "opened before", in Firefox and Chromium.

**By hand**, on 2026-12-30 in a headless GNOME session of Ubuntu 26.04, with a virtual keyboard: icon and window id, umlauts, accents from dead keys, Ctrl+Q right after
typing, "opened before" after a restart, the window beside another claudia and *Try Again*, and 125 % scaling.

**Not tried yet:** a Japanese input method, the Orca screen reader, 150 % scaling, a page whose process breaks down, and a whole day's work.

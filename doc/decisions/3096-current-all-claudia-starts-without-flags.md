---
id: D3096
title: "claudia starts without flags, on the system's data folder and the checkout's web build"
status: current
applies-to: all
date: 2026-12-23
round: "E18.2: starting claudia and creating a text"
supersedes: []
superseded-by: []
---

# D3096 · claudia starts without flags, on the system's data folder and the checkout's web build

Without `--data`, the data folder is the system's place for a program's data: `$XDG_DATA_HOME/claudia`, else
`~/.local/share/claudia`, on Linux; `~/Library/Application Support/claudia` on macOS; `%APPDATA%\claudia` on Windows.
A variable that names no absolute path is passed over; with none left, claudia refuses to start and asks for `--data`.

Without `--web`, it serves `web/.output/public` of the checkout it was built from, if that holds a page. When there is
none, the log and the page at `/` say how to build it. The log names both folders. `cargo run` at the top of the
checkout starts it.

`--debug` needs `--data`: the debug route answers with documents' content (D3101), so it never serves the default
folder.

**Notes.** The owner asked for it on 2026-12-19 (Taiga #1136, the starting-claudia talk, A11–A13, A15) and agreed on
2026-12-23 that it belongs to E18.2. The checkout's path is built into the program, which suits a program built by the
person who runs it; an installed claudia needs another place for its web build, which is for the packaging to decide.
Adds to D3084 and D3085, which stand.

Extended, 2026-12-23, by D3222: the documents are in `Documents/Claudia`, or with `--data` in `Claudia` inside that folder.
The data folder keeps the rest.

---
id: D3320
title: "The page says what the menus hold, and the desktop client draws them"
status: current
applies-to: all
date: 2026-12-30
round: "E18.12 The Linux desktop client (Taiga #997)"
supersedes: []
superseded-by: []
---

# D3320 · The page says what the menus hold, and the desktop client draws them

1. A desktop client is a frame around the web UI. It knows windows and files, and neither documents nor what the menus hold.
2. The page sends the finished menu bar: for each entry its action, words, key and tick, whether it is greyed, and whether the client carries
   it out. The client draws it with the system's menus and reports what was chosen. The front page sends a short one.
3. The client carries out only copy, cut, paste and Quit itself.
4. They talk by contract 2, eight kinds of messages, whose Rust types are in `claudia-protocol` (D3014, D3015). It replaces contract 1 of the
   Python version.
5. Files don't go through the contract. The page chooses and saves them as in a browser, WebKit asks the client, and the client shows the system's dialog. The
   contract says only that a file was dropped, and what became of one that was saved.

**Notes.**

*Why.* The web client and the desktop client may not diverge. A new entry or a translation reaches the client without a line of Rust.

*Rejected.* (a) A fully native client: all three editors would be built and kept up twice; the owner chose the native frame on 2026-12-30.
(b) The client building the menus from the definition, as the Python clients and the trial did: it needs the results of the rules from the page
anyway, and translations of its own. (c) Files in pieces through the contract, as in the Python version: not needed, as the trial showed.

*Follows.* The menus follow the context as D3108 says. A click on a greyed entry gives no reason in a GTK menu, as it does in the browser. The web UI drops
contract 1. How often the menu bar goes out while somebody types is measured when it is built.

The design is in `doc/notes/e18-12-architecture.md`. Agreed by the owner on 2026-12-30.

# peer-text

A learning spike: peer-to-peer text editing with **character ids**, after Matthew Weidner's paper "Text Editing with Character IDs: Collaboration Made Simple" and his library Articulated. No central server: every running copy is a peer that keeps the whole document and its whole history.

It shows five things:

1. **Copies converge.** Several people type in the same text at the same time, and every
   copy ends up identical (compare the `fingerprint` in the header of each window).
2. **Offline catch-up from anyone.** A peer that was offline gets what it missed from
   whoever is reachable, not only from the person who wrote it.
3. **Runs** (version 2). Consecutive characters typed by one device are stored, and sent,
   as one run: "device a, counters 1 to 5, 'hello'". The header shows "N chars in M runs".
4. **Lock sessions** (version 2; ±n characters since version 3). Ctrl-L locks
   `LOCK_RADIUS` characters on each side of your cursor (5 by default; the constant is at
   the top of `src/lock.rs`). Others see your typing there as a live preview but cannot
   edit it. At release your session goes out as a few run inserts and at most one delete;
   what you typed and deleted again never leaves your machine.
5. **A B+ tree** (version 3). The runs live in a tree whose nodes count the characters
   below them, so finding an id or a cursor position takes one step per tree level, not
   one per run. The header shows the tree's depth.

## Build

You need Rust. If `cargo --version` doesn't work yet, install it from <https://rustup.rs>.

```sh
cd peer-text
cargo build          # downloads 3 crates the first time, then compiles
cargo test           # 26 tests: 200 random three-peer runs, 3,000 random edits checked against version 1's list
```

## Run three peers

Open three terminals in the `peer-text` folder:

```sh
cargo run -- --name Ana --port 7001 --peer 127.0.0.1:7002 --peer 127.0.0.1:7003
cargo run -- --name Ben --port 7002 --peer 127.0.0.1:7001 --peer 127.0.0.1:7003
cargo run -- --name Cem --port 7003 --peer 127.0.0.1:7001 --peer 127.0.0.1:7002
```

(Everything after `--` goes to the program, not to cargo.) On a LAN, use the other
machines' addresses instead of `127.0.0.1`.

Keys: type to write · arrows, Home, End · Backspace, Delete · **Ctrl-L** lock/release the
text around your cursor · **Ctrl-O** offline/online · **Ctrl-T** show the runs · **Ctrl-B** forget others'
locks (if a holder crashed) · **Ctrl-Q** quit.

## Things to try

1. **Type in all three windows at once.** The fingerprints stay equal, and words typed at the same spot don't get mixed letter by letter.
2. **Cursor stability.** Put your cursor in the middle of a word in Ben's window; type a line above it in Ana's. Ben's cursor stays next to the same letter: it is stored as the id of the character left of it, not as a number.
3. **Offline catch-up from someone else.** Press Ctrl-O in Cem's window, type in Ana's and in Cem's, quit Ana (Ctrl-Q), then press Ctrl-O in Cem's again. Cem gets Ana's work from Ben, and Ben gets Cem's. Ana's work survives without Ana.
4. **Join late.** Start a fourth peer that only knows Ben:
   `cargo run -- --name Dia --port 7004 --peer 127.0.0.1:7002`. It receives the whole history from Ben.
5. **Look inside.** Press Ctrl-T: you see the runs around your cursor, with device id,
   counters, Lamport timestamps, and the deleted runs (✗) that tombstones form. Type a word, then type into its middle from another window, and watch the run split in three.
6. **Lock some text.** Ctrl-L in Ben's window, type with a few typos and Backspaces, and watch the yellow preview in the others. Try to type into the yellow text from Ana's: refused; a few characters further on: fine. Ctrl-L again: the status line tells how many ops went out and how many typed characters never left Ben's machine.
7. **Two claims at once.** Take Cem offline, lock some text there and type; lock the same place in Ana's window and type. Bring Cem online: the earlier claim (lower Lamport timestamp, then lower device id) wins everywhere, and the other program gives way by sending its session as ordinary ops.

## How much faster is the tree?

`cargo test --release -- --ignored --nocapture timing` inserts characters at random
places (so nearly every character becomes its own run, the worst case) and asks for the
cursor position after each. On the machine this was built on:

| Inserts | Version 2 (list of runs) | Version 3 (B+ tree) |
| ------- | ------------------------ | ------------------- |
| 5,000   | 21 µs each               | 2.2 µs each         |
| 20,000  | 117 µs each              | 2.7 µs each         |
| 50,000  | 430 µs each              | 2.7 µs each         |

Version 2 gets slower as the document grows; version 3 hardly does.

## What this spike leaves out on purpose

- **Locks are a courtesy among online peers.** A peer that is offline cannot see locks, and its edits merge anyway. While you hold a lock, edits that others made inside your locked text without seeing the lock appear only after you release. A lock released while offline stays on others' screens until you reconnect (Ctrl-B clears others' locks by hand).

- **No saving.** Quit a peer and its copy is gone (others still have it). Each start is a new device with a new device id.

- **No signatures and no encryption.** Anyone who can connect can read and write.

- **Plain text only**, no formatting; no Up/Down keys, no undo.

- **The tree never shrinks.** Nodes are split when full but never merged, because runs are only ever joined within one leaf. Fine for an editor session; a long-lived document would want the textbook merge step too.

## Files, in reading order

| File             | What it does                                                                                                   |
| ---------------- | -------------------------------------------------------------------------------------------------------------- |
| `src/id_list.rs` | The list of characters with permanent ids, stored as runs: insert after, delete, tombstones, the ordering rule |
| `src/replica.rs` | One device's copy: ops, history, Lamport timestamps, version vector, waiting room                              |
| `src/tree.rs`    | The B+ tree that holds the runs: counts, leaf links, the id map                                                |
| `src/lock.rs`    | Locks on ±n characters, shared between peers, and lock sessions                                                |
| `src/net.rs`     | TCP connections and the messages peers exchange (`Hello`, `Ops`, `Lock`, `Unlock`, `Preview`)                  |
| `src/ui.rs`      | The terminal editor; ties document, network and screen together                                                |
| `src/main.rs`    | Reads the command line and starts everything                                                                   |

# The first P2P cut: plan

Dec 16, 2026 · agreed with the owner; tasks in Taiga, tag `p2p-cut` · brought up to date Dec 18, 2026

## Where we are (Dec 18, 2026)

| State             | Tasks                                                                                                    |
| ----------------- | -------------------------------------------------------------------------------------------------------- |
| On main           | Step 0 (#1021, #1022, #1023, #1027); #1083; #1087 (opening ids, D3074); the architecture note (#1078, `doc/notes/p2p-cut-architecture.md`); the kernel handbook (#1079); #1050 (typing, D3120–D3122); #1058 (the wire, D3160–D3164); the scenarios of #1057 and #1065 (`doc/specs/p2p-cut/`); #1088; #1041 (the `claudia` program, D3080–D3086); #1098 (a document as one JSON Lines file, D3087, D3088) |
| Pull requests     | #1051 (40); #1052 (42, on 40); the design skeleton (43, `doc/notes/p2p-cut-design-skeleton.md`, all ten questions answered by the owner) |
| Being built       | #1043 (the document host); #1115 (on #1052's branch)                                                     |
| Next              | #1117 beside #1043; then #1044, #1045, #1046; #1113 before #1053; #1116 before #1060; Step 1's #1042, #1049, #1059, #1062 in the skeleton's order |

## Goal

A clean cut of high quality that shows the kernel design and the peer-to-peer approach work in principle.

- Two devices, each a `claudia` program with its own replica and its own store, sync peer to peer.
- Two people type at the same time in composes and see each other's cursors, locks and previews.
- The text converges on both devices.
- No encryption.

Everything else is breadth and comes later.

## Setup

```text
 Ana's browser                        Ben's browser
 (composes, protocol 4)               (composes, protocol 4)
        │ WebSocket                          │ WebSocket
        ▼                                    ▼
 ┌──────────────────┐   connection   ┌──────────────────┐
 │ claudia (device) │◄──────────────►│ claudia (device) │
 │ replica + store  │ steps, locks,  │ replica + store  │
 └──────────────────┘ presence       └──────────────────┘
```

A browser window talks only to its own device. Devices are given each other's addresses by hand.

## Step 0 · Finish what M1 left open (E18.1)

The cut builds on these, so they come first:

| Task  | What                                                                                     |
| ----- | ---------------------------------------------------------------------------------------- |
| #1022 | The agreed renames (chunk, paragraph break, claimant, locked text …) before more code uses the old names |
| #1021 | The creating step: the document's id, main named by it, the first paragraph break        |
| #1023 | The decisions agreed on Dec 16 made current; skip a refused undo; D3060–D3079 reserved, P1–P11 as decisions |
| #1027 | Characters before the first paragraph break (the part Enter and Backspace need)          |

Taken into the cut's tasks instead of done separately:

| Task  | Goes with                 | Why                                                                        |
| ----- | ------------------------- | -------------------------------------------------------------------------- |
| #1029 | #1059, #1062 (sync, join) | Sending only what a version vector misses, and joining from a pruned peer  |
| #1028 | #1059 (sync)              | Limits on what peers send (buffer, parents, bytes); sync can re-offer what is dropped |

## Step 1 · Three things side by side

| Track            | Tasks                       | What                                                                 |
| ---------------- | --------------------------- | -------------------------------------------------------------------- |
| Typing decision  | #1050                       | How browser typing maps onto a lock session; a decision with a spike. The riskiest point |
| Program, harness | #1041, #1098, #1042, #1049  | The `claudia` program, a document as one JSON Lines file, handshake and dispatch, test harness with fingerprint |
| Connection       | #1058, #1059, #1062         | The wire between devices (decision), syncing steps, joining; first headless, no browser |

#1050 and #1058 are decisions that come to the owner before code builds on them.

## Step 2 · Text and the host (one device)

| Task  | What                                                                          |
| ----- | ----------------------------------------------------------------------------- |
| #1051 | Reading text: paragraphs as text chunks with ids, and text anchors (pull request 40) |
| #1052 | Editing text: typing, Delete, Enter, Backspace through lock sessions           |
| #1088 | Recovery: every claim is stored before it is sent (done: it is)                |
| #1043 | The document host: one task per open document, open from program start to stop |
| #1117 | Two kernel reads the document host needs: a branch's text with the author's own pending steps, and the live session's text |
| #1115 | A step that names a hidden character made replicas diverge (found by #1052)    |
| #1116 | A step made on top of a hidden step shows nothing, unmarked, until the release |
| #1044 | Lock sessions in the host: timers, hand-over, edges, saving                    |
| #1045 | Crash recovery: a saved session is released on opening                         |
| #1046 | Create and open a document                                                     |
| #1113 | The four readings of "run" get composite names, before #1053 builds on them    |
| #1053 | Text methods and events: id operations placed by the core                      |
| #1054 | Typing and preview events with their text                                      |
| #1047 | Presence and locks for the device's own windows                                |

## Step 3 · The composes window

| Task  | What                                                                  |
| ----- | --------------------------------------------------------------------- |
| #1048 | The session layer on protocol 4 for the cut                            |
| #1055 | The text view: visible text as runs with ids                           |
| #1056 | Others' cursors, locked areas, previews and pending marks: the own-window half before #1057, the between-devices half after #1061 |
| #1057 | Scenarios on one device: typing, Enter, Backspace, locks between two windows |

## Step 4 · Between devices

| Task  | What                                                                         |
| ----- | ---------------------------------------------------------------------------- |
| #1060 | Syncing locks: claims, pending steps, acknowledgements                        |
| #1061 | Presence and previews between devices                                         |
| #1063 | Offline and back: work while apart goes on an offline branch; it goes to main when only one side wrote, and stays an unmerged branch when both did (#1099, D3120, D3061) |
| #1064 | Convergence with real processes: faults, restarts, late claims, skewed clocks |
| #1108 | A formal rule for claims made on a skewed clock                               |
| #1107 | Every time written to a file or sent between devices is UTC                   |
| #1065 | The two-device scenario end to end, and a guide to run it by hand             |
| #1106 | Two virtual machines, each running claudia, type in one document              |

## Critical path

As the design skeleton's order of work has it (§7, Dec 18, 2026); #1050 is on main and #1051 in review.

```text
#1052 → #1043 (with #1117) → #1044 → #1053 → #1042 → #1048 → #1055 → #1057 → #1063 → #1065
```

## Limits of the cut, on purpose

- One typing window per device: the store keeps one saved session per device.
- Offline work goes to main by itself only when nobody else wrote meanwhile; when both sides wrote, it stays an
  unmerged branch. Offering it to the person is #1066, after mock-ups; merging in part is #1101.
- A copied file may carry its author's unreleased claim (#1100, accepted for the cut).
- The connection between devices is unauthenticated and unencrypted, for development only; the listener is on
  127.0.0.1 unless an address is named (D3160).

## Left for later

- Encryption, keys, signatures; people, roles, invitations.
- Finding peers automatically; connections across routers.
- An owner releasing a vanished device's lock (#1034); dishonest peers (#1030).
- Styles, undo in the window, checkpoints, history, chat; the Python load test.
- From E18.1, not on the cut's path: tree moves (#1024), snapshots (#1025), undo limits (#1026), sealing (#1031),
  redact (#1032), telling people beyond pending steps (#1033), domain parts (#1035), cells (#1036), costs (#1037),
  the restore question (#1038), position keys (#1039), recording what is passed over (#1040).

# The first P2P cut: plan

Dec 16, 2026 · agreed with the owner; tasks in Taiga, tag `p2p-cut` · brought up to date Dec 20, 2026

## Where we are (Dec 20, 2026)

Steps 0 to 2 are on main, and so is the half of Step 3 that covers a device's own windows. Two windows on one device
type in one document, see each other's carets, held words and previews, and a device killed mid-typing gets its text
back. What is left is the one-device scenarios as tests (#1057) and all of Step 4, between devices.

| State | Tasks |
| ----- | ----- |
| On main, Ready for test in Taiga | Step 0 (#1021, #1022, #1023, #1027); #1083, #1087, #1088; the architecture note (#1078), the kernel handbook (#1079), the design skeleton (pull request 43); Step 1 (#1041, #1042, #1049, #1050, #1058, #1059, #1098, #1133); #1028 with #1059; Step 2 (#1043, #1044, #1045, #1046, #1047, #1051, #1052, #1053, #1054, #1113, #1115, #1117, #1124, #1127, #1144); #1121, #1140, #1142; Step 3's #1048, #1055 and #1056's own-window half; the owner's decision answers, part 1 (pull request 62) |
| Waiting for the owner | The decision interview, part 2: D3100, D3101, D3162's amendment, D3165, D3166, the new D3095, D3107, D3133, D3134, #1131's caps, #1125's names, the PyO3 and conformance CI jobs, seven new looks without a mock, the wording "held by her / by you in another window", whether #1045 may close before #1060 shows the release on the other device |
| Next on the path | #1057 (one-device scenarios as tests) |
| Then | Step 4: #1060, #1061, #1062, #1132, then #1063, #1064, #1065, #1106; #1056's between-devices half with #1061 |
| Alongside, when they fit | #1116 (before #1060); #1184 (`begin_session`'s flag), #1185 (`body`), #1187, #1186, #1188; #1137, #1180, #1143, #1189, #1190; #1138 (remove protocol 3) once nothing uses it; #1134, #1135, #1136, #1139 (VMs and starting claudia) |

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

## Step 1 · Three things side by side (done, except #1062, which now goes with Step 4)

| Track            | Tasks                       | What                                                                 |
| ---------------- | --------------------------- | -------------------------------------------------------------------- |
| Typing decision  | #1050                       | How browser typing maps onto a lock session; a decision with a spike. The riskiest point |
| Program, harness | #1041, #1098, #1042, #1049  | The `claudia` program, a document as one JSON Lines file, handshake and dispatch, test harness with fingerprint |
| Connection       | #1058, #1059, #1062         | The wire between devices (decision), syncing steps, joining; first headless, no browser |

#1050 and #1058 are decisions that come to the owner before code builds on them.

## Step 2 · Text and the host (one device) (done)

| Task  | What                                                                          |
| ----- | ----------------------------------------------------------------------------- |
| #1051 | Reading text: paragraphs as text chunks with ids, and text anchors            |
| #1052 | Editing text: typing, Delete, Enter, Backspace through lock sessions           |
| #1088 | Recovery: every claim is stored before it is sent (done: it is)                |
| #1144 | The document host's core answers every command in one `HostOutput` (D3094)   |
| #1127 | `Documents` keyed by `DocumentId`; ids parsed at the edges only               |
| #1140 | A large paste is linear; session units as slot splices (D3079)                |
| #1043 | The document host: one task per open document, open from program start to stop |
| #1117 | Two kernel reads the document host needs: a branch's text with the author's own pending steps, and the live session's text |
| #1115 | A step that names a hidden character made replicas diverge (found by #1052)    |
| #1116 | A step made on top of a hidden step shows nothing, unmarked, until the release (not built yet; before #1060) |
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
| #1055 | The text view: visible text as text chunks with ids                    |
| #1056 | Others' cursors, locked areas, previews and pending marks: the own-window half is on main; the between-devices half comes with #1061 |
| #1057 | Scenarios on one device: typing, Enter, Backspace, locks between two windows (next) |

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

What is left, as the design skeleton's order of work has it (§7):

```text
#1057 → #1060 (after #1116) → #1061 → #1063 → #1065 → #1106
```

#1062 (a second device's first replica) and #1132 (diallers for documents created while running) go beside #1060.
#1064 (convergence with real processes) runs once #1060 and #1061 are in.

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

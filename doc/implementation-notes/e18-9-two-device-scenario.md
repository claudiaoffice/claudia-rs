# E18.9 · The two-device scenario end to end

Task #1065 of the first P2P cut: the `@core` scenarios of `doc/specs/p2p-cut/two-devices.feature` (agreed with the
owner on 2026-12-17 and 18) as Playwright Test specs on the TypeScript device harness (D3019), two real `claudia`
programs and the web build's composes window on each; and `doc/notes/two-devices-by-hand.md`, which says how to run the
two devices by hand on one machine or a LAN. It builds on #1060 (locks between devices), #1061 (presence and previews)
and #1063 (offline and back): a scenario that needs one of them not yet on main is `test.fixme`, with the task named
above it, until it is.

| Item | Where | What it is |
| --- | --- | --- |
| `Network` | `tests/e2e/devices/harness/network.ts` | A relay on 127.0.0.1 between the dialling device and the one it dials: `break` passes nothing more on the open connections and refuses new ones; `back` listens again on the same port |
| `test` with `two`, `TwoDevices` | `harness/two-devices.ts` | The background: Ana's and Ben's devices connected through a `Network`, each with a window on "cut" showing the two paragraphs |
| `drawWithin`, `bothKeep`, `breakNetwork`, `seeEachOther`, `alsoWroteBy` | `harness/two-devices.ts` | What the scenarios read of both at once |
| `HarnessDevice.peers`, `copyDocumentFrom`, `says` | `harness/devices.ts` | `--device`; a document's file copied before a start; a line of the log waited for as it comes |
| `ComposesWindow.peerCarets`, `showsCaretAfter`, `bar`, `indicator`, `alsoWrote`; `marksHeldAround(words, holder)` | `harness/composes-window.ts` | The other person's caret with its name, the bar, the connection indicator, the also-wrote notes, held words by whom |
| `HarnessWindow.expectedErrors` | `harness/fixtures.ts` | Console errors one test expects, as while its window dials a device it killed |
| `two-devices/*.spec.ts` | `tests/e2e/devices/` | One file per `@core` rule, one test per scenario, named after it |

## How it works

- **Ben's copy of the document.** A device dials other devices only for the documents it has when it starts
  (`Connections::start`), so the fixture lets Ana create "cut" and write the two paragraphs alone, waits until her
  device keeps them on main, stops it and copies its `document.jsonl` to Ben's data folder, as a person copies a
  claudia file; then Ana's device starts again on the same ports, and Ben's dials hers. Both logs say
  `connected to another device document=<id>` before the windows open.
- **A broken network** is a pulled cable, not a closed connection: on `break` the relay stops passing bytes both ways
  and keeps the sockets open, so that each device learns of it only by hearing nothing for the link's quiet time
  (3 s, D3164), and a new dial is refused. An end a device closes while the network is broken reaches the other end
  only once it is back. On `back` the connections that went quiet are closed and the relay listens on the same port,
  so that Ben's device dials again as it does after any connection ends.
- **Times.** "Within a second" and "within 5 seconds" are measured from the step that ends the scenario's action,
  with the 50 ms polling of the one-device specs. That a letter does not reach the other window is seen by waiting
  one second, as long as a letter may take.

## Assumptions

- Ben's device has the document by a copy of Ana's file made while both are stopped: nothing in the cut offers a
  document to another device yet.
- A window tells its place to the other devices once its caret moves: one just opened, with its caret at the end, is
  seen nowhere. The scenarios move every caret they read, so they do not depend on it.
- The also-wrote note says "their work from their branch", as the window says it until the owner has said how a name
  tells "his" from "her" (`web/app/lib/protocol-4/window-words.ts`); the scenarios say "his" and "her".
- The "Who is here" list is not read: whether it lists the other device's people is open with the owner (#1061).

## Not done

- The `@extended` rules (the race at one place, nothing lost apart, Ben typing while Ana's device is down): after the
  `@core` ones pass on main.
- Firefox was not run here, only Chromium; CI runs both.

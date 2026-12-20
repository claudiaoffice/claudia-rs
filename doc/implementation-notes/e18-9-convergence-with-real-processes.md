# E18.9 · Convergence with real processes

Task #1064 of the first P2P cut: end-to-end convergence tests with real `claudia` programs, scripted over the
protocol, as Playwright Test specs on the TypeScript device harness (D3019) in the project `processes`, which opens no
browser and needs no web build. Two and three devices, concurrent typing, frames dropped, delayed and reordered, a
device killed and restarted, a claim that arrives late, offline work met again, and clocks that differ. It builds on
#1060, #1061 and #1063 (branch stacked on PR 77) and on #1065's harness (PR 76).

| Item | Where | What it is |
| --- | --- | --- |
| `ScriptedWindow` | `tests/e2e/devices/harness/scripted-window.ts` | A window over protocol 4 with no browser: hello (or create), `paragraphs`, `look`, `replace_text` a key at a time, its caret renamed by `named`, every event kept |
| `FaultyLink`, `Way` | `harness/faulty-link.ts` | A relay that reads the peer protocol's frames by length and kind only, and on each way drops, holds back or delays a kind; `cut` and `back` as `Network` |
| `startMesh`, `Mesh`, `converge`, `TRIANGLE`, `CHAIN` | `harness/convergence.ts` | Devices sharing a new document, each pair dialling through a link of its own; waiting until they show one main |
| `HarnessDevice.clockOffset` | `harness/devices.ts` | Starts the device with `--debug-clock-offset` |
| `WallClock`, `--debug-clock-offset` | `crates/claudia-server/src/host/wall_clock.rs`, `program/command_line.rs` | The document hosts' wall clock, set off for the tests (D3185) |
| `convergence/*.spec.ts` | `tests/e2e/devices/` | 18 tests: three devices, late claims, faults, restarts, meeting, skewed clocks |

## What converging means

Every device's fingerprint shows the same `main`, with paragraphs the test expects. Not an empty `pending`: a step
made after a claim's release stays listed as pending for good (P2P design, decision 25), on every device alike.

## Found

- **Bug, Taiga #1200 (size 2):** a key pressed after one's own words lost a lock race between devices is refused as
  `not_found`, and the web client drops it. Fixed in PR 82: it is refused as `locked`, held by the claim that won.
- **Limit, Taiga #1201:** a step lost on a connection that stays up is never asked for again; only a new connection's
  catch-up brings it. TCP loses nothing, so it matters with a lossy transport (#1092).
- **Limit, Q3 (Taiga #1118):** with three devices, two ends that each wrote alone while the middle was down: the first
  to meet it merges, the second finds the first's steps in the middle's first have and keeps its work on its branch.
- **Clock skew, measured on Taiga #1108:** claims hold on the other device for a clock up to 9 s behind (longest time
  10 s); behind by more, they never hold. A clock ahead whose release is lost loses its mark after 10 s (the steady
  clock's cap, D3164), but the other device's keys stay refused until the claim's time plus 10 s by its own clock.

## Assumptions

- The harness makes Ben's and Cleo's replicas by copying Ana's file before they start, as #1065 does, since a first
  replica from another device (#1062) is not on this branch.
- "Late claim" is made by holding back the lock frames of one way while the other device claims the same words.
- A device killed closes its connections at once, so the other goes apart after the 1 s grace (D3181) and types on
  its offline branch, which no claim covers (D3061); a lost release is made by holding lock frames instead.
- D3163's and D3164's first-guess numbers were not tuned: every test converged with them as they are, under 250 ms of
  delay each way.

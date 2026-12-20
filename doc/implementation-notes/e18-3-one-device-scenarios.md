# E18.3 · The one-device scenarios as tests

Taiga #1057 (story E18.3), branch `claude/project-thread-cdatgr`. The 21 scenarios of
`doc/specs/p2p-cut/one-device.feature` run as tests of the device harness (`tests/e2e/devices/`), against a real
`claudia` program and the composes window of the web build in Firefox and Chromium, with every key pressed one by one.
They are TypeScript with Playwright Test (D3019): first written in Python beside the harness's earlier tests, they
were ported once the owner chose TypeScript for new end-to-end tests.

| Item | File (`tests/e2e/devices/`) | What |
| --- | --- | --- |
| `HarnessDevice`, `HarnessDevices` | `harness/devices.ts` | A program with its data folder and ports, started with `--until-input-closes`, stopped by closing its input, killed, read over the debug route |
| `test` (`devices`, `openWindow`) | `harness/fixtures.ts` | Devices stopped at a test's end; pages whose unexpected console errors fail the test; logs on a failure |
| `ComposesWindow` | `harness/composes-window.ts` | A window opened or created through the start page; keys, arrow keys, selection by Shift and arrows; its paragraphs, caret, held words and note read by `data-testid` |
| `AnsweredRequests`, `ComposesWindow.settle` | `harness/composes-window.ts` | The window sockets' requests not answered yet, per socket, from their frames |
| `startScenarioDevice`, `textReads`, `keptParagraphs` | `harness/composes-window.ts` | The background's device; "the text reads" in every window and on the device's main |
| The tests | `one-device/typing-is-kept`, `paragraphs`, `second-window`, `lock-within-paragraph`, `same-place-race` (`.spec.ts`) | One file per rule, one test per scenario, named after it |
| `--until-input-closes` | `crates/claudia-server/src/program/` | The program stops as at Ctrl-C once its standard input closes |

## How the scenarios are read

- **The background.** The device's `settings.toml` sets `idle = 2`, `longest = 10` and `radius = 3`, as the background
  says. The document "cut" is created through the start page; the device names it by its id (D3074).
- **"The text reads".** Every window named draws those paragraphs, and the device's fingerprint shows them on main.
  Main has a lock session's text only once the session ends, so this also waits for the idle time.
- **"The idle time passes".** Waited for by what it does: the device makes the session's step, or the other window's
  marks go.
- **"Before the idle time has passed".** Shown by the held words still being marked when the window shows the text:
  the marks go when the session ends.
- **"Has just typed".** Every letter has been answered by the device (`settle`) and the other window marks the held
  words. `settle` counts a window settled only when four reads in a row, 25 ms apart, find no request waiting, since
  the next edit goes out a moment after the answer before it; it fails when a socket closed with requests open. Without it, a letter typed in the other window can reach the device between two letters of this one, and
  the lock goes back and forth, which is the extended rule's race, not these scenarios.
- **A caret put in the other window's held words** is put there before they are held: inside a preview the window draws
  its own caret at the preview's start, so the arrow keys cannot find the place there.
- **"At once"** (closing the typing window): the window is closed half the idle time after the last letter, and the
  second window must show the text unmarked within 0.7 s of the close, before the idle time could have ended the
  lock; a letter typed there then is taken.
- **Waiting** is `expect.poll`, never a sleep for a fixed time, but for the typing pace in the longest-time scenario and
  the pause before closing in the "at once" scenario.
- **Stopping a device** closes its standard input (`--until-input-closes`): Node can send another program no Ctrl-C on
  Windows, and a killed test run closes the input of the programs it started, so none runs on.
- **The race** (`@extended`): one letter is pressed in each window right after the other. Whichever reaches the device
  first, the test checks the outcome the scenario allows: one letter in both windows and on the device, and the note in
  the window whose letter vanished.

## Found

- Size 3, in the web's text view (#1055), not fixed here: a window closed within moments of typing loses the letters
  it had not sent yet. They go one request at a time, each once the one before is answered (D3120), and a page that
  closes sends nothing more. At a person's pace the queue is empty long before a window closes; a test that types and
  closes at once lost all but the first letter until it waited for the answers. For the owner: accept it as a limit of
  D3120, or send the queue on `pagehide`.

## Not covered

- "For a few seconds": the test checks that the note goes within ten seconds, not that it goes after four.
- "Without a gap" in the longest-time scenario is sampled once per letter, about every 150 ms; a shorter gap would not
  be seen.
- The scenarios that act before the idle time ends (2 s, as the background says) rely on the window and the device
  answering within it. When they do not, the test fails at its wait for the held words, with what it saw, not at
  random later. Three runs side by side on four cores passed.

## Use before delivery (2026-12-20)

The tests are the journey: a real `claudia` (debug build of this branch) serving `web/.output/public`, two browser pages,
keys pressed one by one. In Chromium here, all 21 passed, four runs in a row, one test at a time (`workers: 1`, as the scenarios act within a 2 s idle time). Firefox could not be run here: its
build for Playwright comes from a host this environment does not reach. CI runs both, on Linux, Windows and macOS.
The Python version passed five runs in a row and three side by side before the port.

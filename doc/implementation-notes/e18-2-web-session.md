# E18.2 · The web's session layer on protocol 4

Task #1048 of the first P2P cut, after the design skeleton (`doc/notes/p2p-cut-design-skeleton.md`, §2.1–§2.7, §3.1)
and the transition plan's "The web layer". The composes window speaks protocol 4 to a `claudia` device: it connects,
takes the welcome, keeps who is here and what they lock from protocol 4's events, shows the "Not connected to other
devices" bar and the note that someone else also wrote while apart, and connects again by itself when its device is
gone. The parts are feature modules that stand alone: protocol 3 and `base-session.ts` are obsolete (the owner,
2026-12-19) and are removed in a task of their own; nothing here reuses them. It proposes D3115–D3117, undecided until
the owner agrees their text.

**Since 2026-12-23** the window is the real composes window (`e18-2-composes-window.md`): `DeviceComposesWindow.vue` is
gone, and the session's `state` is now its `device`.

| Item | Where (`web/app/lib/protocol-4/`) | What it is |
| --- | --- | --- |
| `Framing`, `Refused`, `SocketLike` | `framing.ts` | Frames, requests by id and their answers; protocol 4's error as `Refused` |
| `WindowSocket`, `WindowClosed` | `window-socket.ts` | The window's WebSocket on protocol 4: `hello`, `request(method, params)` typed by `Methods`, `on(event, listener)` typed by `Events`, close listeners, `abandon()` (D3117) |
| `DeviceLink`, `DeviceLinkState` | `device-link.ts` | Status and error; connecting, connecting again by itself; `FINAL_CLOSES` and `closeWords` (D3116) |
| `People`, `locksOf`, `Lock` | `people.ts` | Who is here, where each person is, their locks and previews, from the welcome and `joined`, `left`, `ephemeral` |
| `OtherDevices`, `showsNotConnected` | `other-devices.ts` | `connected` and `apart` (D3164, D3129), and the also-wrote notes from `offline_branch` (Q7) |
| `DeviceDocumentSession`, `WindowFeature`, `DeviceComposesSession` | `device-document-session.ts`, `device-composes-session.ts` | The modules over one reactive state, and the text on top (`e18-15-shared-window.md`) |
| `openOnDevice` | `opening.ts` | The first hello; the session keeps its socket and connects again to the welcome's `doc` (D3115) |
| `notConnectedBar`, `lostDeviceBar`, `alsoWroteNote`, `indicatorWords`, `personName`, `myName` | `window-words.ts` | The window's sentences, the scenarios' words |
| `DeviceComposesWindow.vue` | `web/app/components/device/` | The window: indicator, bars, notes, who is here and their locks |
| `document-overlays.css` | `web/app/assets/` | The bar and the closed overlay, shared with `DocumentFrame.vue` |

## How it works

- **Opening** (D3115). `OpenDialog.go` opens or creates on the device with `openOnDevice`; a refusal, or a close
  before the welcome (4426 included), is final and shown in the dialog. Protocol 3 stays only for what the device does
  not do (a recovery key, an upload) and for the dialog inside a protocol 3 document, until protocol 3 is removed. The
  welcome gives a `DeviceComposesSession`, which takes the welcomed socket; `app.vue` shows it in
  `DeviceComposesWindow`. `create: true` goes only in the very first hello; connecting again goes to the welcome's `doc`.
- **The socket.** Frames as D3005 says, in `framing.ts`, which knows frames and not methods. An event is dispatched only when its name is in `EVENT_NAMES`, a
  record typed `Record<keyof Events, true>`: an event the schema gains fails the type check until it is listed, and an
  event of a newer device is dropped. The one cast of a frame's data to its event's type is in `dispatch`.
- **DeviceLink** (D3116). A close the window did not ask for, other than a final code, sets `reconnecting` and
  tries again after 0.25 s, 0.5 s, then every second, each attempt abandoned after 1 s without a welcome: its hello is refused at once, whether the device ever finishes
  closing or not, and nothing it sends later counts. The second starts when the socket opens; a socket not open after
  5 s is abandoned too. `needOpenSocket()`
  refuses requests while the window is not open. The waits start again after each welcome.
- **Each welcome** is given with its socket to every feature, which replaces what it knew and listens on the new
  socket. People, presence and previews are replaced; `connected` and `apart` are taken; the also-wrote notes stay,
  as the device tells of a branch once.
- **Locks** are presence with `locked: true` and text regions (#1053's answer: the cut's path), read only through
  `locksOf`, so a later shape changes one function. Previews, the held words and the other windows' places came
  later as whole sets (D3133, D3107; `e18-3-own-window-marks.md`).

## Assumptions

- A device answers a hello of another version with `unsupported_protocol` and close 4426 (#1042); the window ends.
- A hello's user and password are sent as typed; the device does not check them in the cut.
- The welcome's `people` are the other windows; this window is `me`, from the welcome's `id`, `user`, `role`, `color`.
- Presence is keyed by the user's name. Two windows of one person on one device share an entry; who the device names
  for its own other window's lock session is #1047's.
- `offline_branch` with `kind: 'offline'` and `active: false` is someone else's work (Q7); this window's own line is
  `active`. The note's name is the branch's `label`, which the device fills, "another device" included, untranslated.
- A note is kept across reconnects of the window to its own device and lost on a reload: the welcome does not carry it.

## Open questions (for the coordinator and the owner)

- **The bar's and the notes' look.** No mock exists (`design/README.md`). The window shows the bars as the document
  frame's banner (apricot) and the notes as a plain list under it, the indicator as a coloured dot with words.
- **The note's pronoun.** The scenarios say "merging his work from his branch"; a name does not say whether "his" or
  "her", so the window says "their". The owner decides the wording, or the device sends a pronoun.
- **The lost-device bar's words.** "The connection to your device was lost. Connecting again… typing waits until
  then." The scenario only says the window "says it lost the connection to her device and refuses typing".
- **"another device"** comes from the device as a label, so it is not translated in the window.

## For the tasks after this one

- **#1055 (text view):** add a `WindowFeature` to `DeviceComposesSession` (its `features` option); in `welcome`, take the
  text and listen to `text`, `named`, `waiting`, `released` and `other_waited` on the socket. Send with
  `session.needOpenSocket().request(...)`, which refuses while the window is not open. Put the view into
  `DeviceComposesWindow.vue`.
- **#1056 (marks):** draw from `state.presence`, `state.previews` and `locksOf(state)`. Done for one device in
  `e18-3-own-window-marks.md`, from `held`, `people` and `previews`.
- **#1047:** the `user` of the device's own other window's lock session in presence.

## Tests

`web/tests/protocol-4/`, against a scripted device (`scripted-device.ts`) and time moved by hand (`manual-time.ts`):

- `window-socket.test.ts`: hello and welcome, refusals, a close before the welcome with its code, typed requests,
  events by name, frames dropped (not JSON, an unknown event, an answer nobody waits for), an attempt abandoned on a
  device that never reports the close, requests refused when abandoned, no frame after a close, close listeners.
- `device-link.test.ts`: open, a welcomed socket taken, a refused hello, connecting again with its waits (must not
  break), an attempt given up after a second, also on a stuck device, the count started again, every final code, an
  unasked 1000, 1001, 1011 and 4512 retried, `restarted` and `closed` refusals retried, `held` final, a refusal or a
  final close on the way back, closing.
- `people.test.ts`: who is here and their locks from the welcome (must not break), joined and left, presence, previews,
  regions that are not text, a new welcome.
- `other-devices.test.ts`: the also-wrote note (must not break), the note once and only for others' offline branches,
  kept across reconnects, the bar while apart (must not break), no bar on a lone device.
- `device-composes-session.test.ts`: connect, welcome, who is here and their locks (must not break); 4426 and
  `unsupported_protocol` thrown like any refusal, nothing falls back; other refusals thrown; another app refused;
  connecting again to the welcome's `doc` without creating (must not break), an old socket's events ignored; features;
  the App Language; presence; closing.
- `window-words.test.ts`: the scenarios' sentences, the indicator's words, a person without a name.

## Use before delivery (2026-12-19, against #1042's `e18-2-window`, at 549ff867 and again at b5af5a1a)

`target/debug/claudia --data <folder> --port <port> --web web/.output/public`, the web build of this branch, the
built-in browser (Chromium), its pane hidden, so that both windows ran as background pages:

- The device serves the page; the Open dialog with `?app=composes`, a name and any password creates a document by a
  protocol 4 hello: the window shows the new id, "Connected to your device", and "You" under "Who is here".
- A second window opens the document by that id and lists the first as "Someone without a name": a device whose
  settings give no author name sends `user: ""` (#1041), which drew an empty line before (fixed).
- At b5af5a1a the welcome carries `connected: false, apart: false` (a lone device: no bar), and `presence` is
  answered (checked with a WebSocket client).
- The device killed (`kill -9`): both windows show at once "The connection to your device was lost…" and "Connecting
  to your device again…". Started again, they come back by themselves, to the created document (the welcome's `doc`).
- Found and fixed at b5af5a1a: in a background tab under load (load average about 50), the browser opened a socket
  more slowly than the 1 s each attempt had, counted from making the socket; every attempt was abandoned before it
  opened, and the windows never came back. The second now starts when the hello goes out; with it, the window was
  back within 5 s of the restart.

## What could not be run

- The protocol 3 journeys (`web/e2e/*.cjs` against the Python server) no longer open a document through the Open
  dialog: it opens and creates on a protocol 4 device only (the owner, 2026-12-19), and the Python server refuses that
  hello with 4426. They go with protocol 3's removal. CI does not run them.

Verified only against the scripted device, with the task that brings the real events:

- Who is here and their locks from `joined`, `left` and ephemeral `presence`, and the previews: the device's own
  windows come with #1047, other devices' with #1061. The host has no event yet for another window coming or going
  (#1042 lists it as deferred to #1047); until then each window's welcome lists who was there at its hello.
- `connected` and `apart` (the indicator and the "Not connected" bar): #1061 (connected, D3164) and #1063 (when a
  device is apart, Q1).
- The also-wrote note from `offline_branch`: #1063 (both wrote, #1099).
- The final close codes and the `restarted` refusal on a live device: #1042's paths, not provoked by hand.
- Firefox: only Chromium was run.

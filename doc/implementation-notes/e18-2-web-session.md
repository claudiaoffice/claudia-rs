# E18.2 · The web's session layer on protocol 4

Task #1048 of the first P2P cut, after the design skeleton (`doc/notes/p2p-cut-design-skeleton.md`, §2.1–§2.7, §3.1)
and the transition plan's "The web layer". The composes window speaks protocol 4 to a `claudia` device: it connects,
takes the welcome, keeps who is here and what they lock from protocol 4's events, shows the "Not connected to other
devices" bar and the note that someone else also wrote while apart, and connects again by itself when its device is
gone. The parts are feature modules beside the protocol 3 session, which is not touched. It proposes D3115–D3117,
undecided until the owner agrees their text.

| Item | Where (`web/app/lib/protocol-4/`) | What it is |
| --- | --- | --- |
| `WindowSocket`, `WindowClosed` | `window-socket.ts` | The window's WebSocket on protocol 4: `hello`, `request(method, params)` typed by `Methods`, `on(event, listener)` typed by `Events`, close listeners (D3117) |
| `Reconnecting`, `WindowLinkState` | `reconnecting.ts` | Status and error; connecting, connecting again by itself, the final close codes (D3116) |
| `People`, `locksOf`, `Lock` | `people.ts` | Who is here, where each person is, their locks and previews, from the welcome and `joined`, `left`, `ephemeral` |
| `OtherDevices`, `showsNotConnected` | `other-devices.ts` | `connected` and `apart` (D3164, D3129), and the also-wrote notes from `offline_branch` (Q7) |
| `ComposesSession4`, `WindowFeature` | `composes-session.ts` | The modules over one reactive state; further features (#1055's text view) join by `WindowFeature` |
| `openOnDevice` | `opening.ts` | Hello with protocol 4; `null` from a protocol 3 server, which the Open dialog then opens as before (D3115) |
| `notConnectedBar`, `lostDeviceBar`, `alsoWroteNote`, `indicatorWords` | `window-words.ts` | The window's sentences, the scenarios' words |
| `DeviceComposesWindow.vue` | `web/app/components/device/` | The window: indicator, bars, notes, who is here and their locks |

## How it works

- **Opening** (D3115). `OpenDialog.go` calls `openOnDevice` first, unless the person brings a recovery key or an
  upload. A close with 4426, or an `unsupported_protocol` refusal, means a protocol 3 server: `openSession` runs as
  before. A protocol 4 welcome of a composes document gives a `ComposesSession4`, which takes the welcomed socket;
  `app.vue` shows it in `DeviceComposesWindow`. `create: true` goes only in the very first hello.
- **The socket.** Frames as protocol 3's (D3005). An event is dispatched only when its name is in `EVENT_NAMES`, a
  record typed `Record<keyof Events, true>`: an event the schema gains fails the type check until it is listed, and an
  event of a newer device is dropped. The one cast of a frame's data to its event's type is in `dispatch`.
- **Reconnecting** (D3116). A close the window did not ask for, other than a final code, sets `reconnecting` and
  tries again after 0.25 s, 0.5 s, then every second, each attempt given up after 1 s without a welcome. `need()`
  refuses requests while the window is not open. The waits start again after each welcome.
- **Each welcome** is given with its socket to every feature, which replaces what it knew and listens on the new
  socket. People, presence and previews are replaced; `connected` and `apart` are taken; the also-wrote notes stay,
  as the device tells of a branch once.
- **Locks** are presence with `locked: true` and text regions (#1053's answer: the cut's path), read only through
  `locksOf`, so a later shape changes one function. A preview is kept while its person's presence is locked.

## Assumptions

- The device answers a hello of another version with close 4426 (asked of #1042 in the intercom).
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

- **#1055 (text view):** add a `WindowFeature` to `ComposesSession4` (its `features` option); in `welcome`, take the
  text and listen to `text`, `named`, `waiting`, `released` and `other_waited` on the socket. Send with
  `session.need().request(...)`, which refuses while the window is not open. Put the view into
  `DeviceComposesWindow.vue`.
- **#1056 (marks):** draw from `state.presence`, `state.previews` and `locksOf(state)`.
- **#1047:** the `user` of the device's own other window's lock session in presence.

## Tests

`web/tests/protocol-4/`, against a scripted device (`scripted-device.ts`) and time moved by hand (`manual-time.ts`):

- `window-socket.test.ts`: hello and welcome, refusals, a close before the welcome with its code, typed requests,
  events by name, frames dropped (not JSON, an unknown event, an answer nobody waits for), close listeners.
- `reconnecting.test.ts`: open, a welcomed socket taken, a refused hello, connecting again with its waits (must not
  break), an attempt given up after a second, the count started again, every final code, a refusal or a final close on
  the way back, closing.
- `people.test.ts`: who is here and their locks from the welcome (must not break), joined and left, presence, previews,
  regions that are not text, a new welcome.
- `other-devices.test.ts`: the also-wrote note (must not break), the note once and only for others' offline branches,
  kept across reconnects, the bar while apart (must not break), no bar on a lone device.
- `composes-session.test.ts`: connect, welcome, who is here and their locks (must not break); protocol 3's refusal
  gives `null`; other refusals thrown; another app refused; connecting again without creating (must not break);
  features; the App Language; presence; closing.
- `window-words.test.ts`: the scenarios' sentences, the indicator's words.

## Use before delivery (2026-12-19, against #1042's `e18-2-window` at 549ff867)

`target/debug/claudia --data <folder> --port 8765 --web web/.output/public`, the web build of this branch, the
built-in browser (Chromium):

- The device serves the page; the Open dialog with `?app=composes`, a name and any password creates a document by a
  protocol 4 hello: the window shows `10183e2ada27bbdd-1`, "Connected to your device", and this window in "Who is here".
- A second window opens the document by that id; its welcome lists the other windows (checked with a WebSocket client:
  `people` with ids 0 and 1).
- The device killed (`kill -9`): both windows show at once "The connection to your device was lost…" and "Connecting
  to your device again…". The device started again: both windows are back by themselves within a second or two, on
  the created document (the welcome's `doc`, not the typed id).
- Found and fixed: a device without an author name sends `user: ""`, which drew an empty line; the list now says
  "Someone without a name" and "You".

## What could not be run

Verified only against the scripted device, with the task that brings the real events:

- Who is here and their locks from `joined`, `left` and ephemeral `presence`, and the previews: the device's own
  windows come with #1047, other devices' with #1061. At 549ff867 the host sends no people or held events yet.
- `connected` and `apart` (the indicator and the "Not connected" bar): #1061 (connected, D3164) and #1063 (when a
  device is apart, Q1).
- The also-wrote note from `offline_branch`: #1063 (both wrote, #1099).
- The final close codes and the `restarted` refusal on a live device: #1042's paths, not provoked by hand.
- Firefox: only Chromium was run.

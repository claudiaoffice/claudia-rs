# E18.9 · Presence and previews between devices

Task #1061 of the first P2P cut, after D3162–D3164, the design skeleton's §2.3, §3.4, §3.5 and its paragraph on #1061,
and the task's description as changed with the owner on 2026-12-18. Someone on another device is seen like someone in
another window of the same device: where their caret and selection are, what they hold, what they type, with the name
their presence carries. It writes D3175 (the bodies, format 1), D3176 (when what another device shows goes), D3177
(whose lock a refusal names) and D3178 (Who is here lists other devices), all agreed by the owner on 2026-12-20.

| Item | Where | What it is |
| --- | --- | --- |
| `PresenceBody`, `PreviewBody`, `PresenceBranch`, `PresenceCaret`, `PeerWindowPlace`, `ReadBody`, `author_colour` | `host::peer_bodies` | The bodies, format 1 (D3175): a format byte, then `postcard` |
| `Message::Presence`, `Message::Preview` | `connection::wire` | Kinds 7 and 8: key and number in the clear, the body as it came (D3162, D3165) |
| `PeerPlace`, `PresenceOutbox` | `host::presence_outbox` | One connection's presence and previews waiting to go: the latest per key only, taken out all at once |
| `PresenceRequest` | `host::connections` | A channel of its own, which the document host serves after the windows and before the connections (D3162) |
| `ConnectionEvent::Place` | `host::connections` | A place for a connection: routed to its outbox, never its channel |
| `DocumentHost::subscribe_places`, `peer_place`, `forget_places_of`, `peer_author_name` | `host::document_host::peer_places` | The core: keep, pass on, forget, share its own |
| `PlaceWindow`, `PeerWindow`, `HeldBy`, `Typist`, `PreviewId::Claim` | `host` | What a window is shown of another device |

## How it works

- **Out.** Each finishing step ends by sharing the device's presence when it changed, or 2 s after it was last sent,
  and its live session's preview when it changed, each numbered anew from one counter, to every connection
  subscribed. A connection subscribes right after it attaches and is given every presence and preview known, the
  device's own made then if it was never sent. The exchange sends what its outbox holds once the other's first have
  came, before catch-up, and from then on before every frame of steps (D3162).
- **In.** Presence and previews go to the document host on their own channel. Of each opening and claim only a greater
  number is news; news is passed on to every other connection subscribed, never back (D3162). The same number come
  another way adds that connection to the ways the presence came.
- **Forgetting.** Presence goes 5 s after it last came, or once every connection it came on has closed. A preview stays
  while its claim may hold: it goes when the claim is here and holds nothing, the claim is older than the longest time,
  or the longest time after its first preview came (D3164). All of it is done at the start of the finishing step, so
  that windows are told in the same step.
- **Shown.** A window is shown other devices' places on its author's branch, each part that names a character here;
  their previews and held words only on main (D3176). Held words of another device are its claims that hold on main,
  placed by the claim's preview.
- **Protocol 4.** Peer places are `people` items with `own_window: false`, named by a number the device gives each
  window of another device, from 2^31 up, while its presence is kept; the same window joins and leaves "Who is here" by
  that number through the welcome's `people` and the `joined` and `left` events (D3178). Previews and held words of
  another device are named by the claim's id, as a step is (D3130).

## Assumptions

- Times are the wall clock in whole seconds that the document host is told (`HostNow`); the skeleton's monotonic half
  of `HostNow` is not built yet. So "5 s" is between 5 and 6 s, and a clock set back holds presence longer; it also
  makes the device's own presence due at once, so that it is not held back until the clock is there again.
- A presence's colour reaches the windows only as `#rrggbb` (D3175); any other is replaced by the colour this device
  picks by the author's id.
- Any device may send presence for any opening, with any number, as it may send any step: the connection is
  unauthenticated in the first cut (`doc/notes/p2p-cut-plan.md`). A number of `u64::MAX` would hold that opening's
  presence until it is forgotten.
- Until #1060 takes lock entries in from other devices, another device's claim is never here: its preview stays the
  longest time after it came, also after its session ended, and no held words of another device show between real
  devices. With #1060 both follow the claim and its release.
- A claim whose preview is not here is drawn from the characters it holds, in the order of main's text (D3176).

## Open

- Whose lock a `locked` refusal names: answered by the owner as D3177 and built.
- The web's half (#1056): unknown people keyed by window id, colours by connection, drawing other devices' places.
- Browser journeys of two devices: not run; covered headless by `syncing_steps`' presence tests, and the page object
  of `tests/e2e/devices/composes_window.py` (#1057) is there to build them on.
- `failing_stores::creating` and `settings`' unreadable-file test fail when the tests run as root, on main as well.

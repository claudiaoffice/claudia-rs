# E18.14 · Sending a document to another device

Taiga #1216, the first half of track B in `doc/notes/e18-14-architecture.md`. The decisions are D3212 to D3214, not yet agreed by the
owner. The list of other places, renaming, Connect, removing, and a different device at a known address are #1217.

| Item | Where | What it is |
| --- | --- | --- |
| `Places` | `crates/claudia-server/src/places.rs` | This device, the places it knows, the connections to them and the offers, as state: no socket, no document |
| `ThisDevice`, `KnownPlaces` | `places/this_device.rs`, `places/known.rs` | `device.toml` and `places.toml` |
| `Offers`, `PlaceLink` | `places/offers.rs`, `places/links.rs` | The offers of this run, and what comes on the connection to a device that counts |
| What the person does | `places/person.rs` | Sending, taking back, answering, reading how it ended |
| `DeviceShown` | `places/shown.rs` | All that a page shows, sent whole at each change |
| `OwnAddress`, `DeviceAddress` | `places/address.rs` | The address to tell somebody, and the one somebody typed |
| `PlaceConnection` | `connection/place_connection.rs` | A place connection: carries what `Places` has to say, and finds the common documents by their tags |
| Diallers | `connection/dialling.rs` | One for each place, each offer whose device is looked for, each common document, and each document fetched |
| `listen`, `Admissions` | `connection/listening.rs`, `connection/caps.rs` | The listener, and its limits (D3213) |
| `Documents::fetch`, `here` | `documents/first_replica.rs` | A document that comes, and the documents the places are told of by tags |
| Routes | `web/device.rs` | `/api/device` (D3214) |
| `this-device.ts` | `web/app/lib` | The page's side of it |
| `SendDocumentDialog`, `OfferNotices`, `ThisPlace` | `web/app/components` | Mocks 3, 4 and 5 |
| Fuzz target `frames` | `crates/claudia-server/fuzz` | Random bytes as another device's frames; a minute in CI |

## Why it is so

- *State apart from sockets.* What goes wrong with offers goes wrong when connections break, cross and come twice. As the state knows
  neither a socket nor a clock of its own, a test plays any order of events on two devices in milliseconds. It found one: Ben
  accepts, a long break follows before his device is told the document, he is asked again and declines, and Ana kept him as a place.
- *The module's direction.* The architecture note draws `places` using `connection`. It is the other way round here: `connection`
  carries what `places` says, so that `places` needs no network.
- *One `Places` lock, held for moments.* Writing `places.toml` happens under it, when an offer is accepted or a device's name changed.
- *The diallers end by themselves.* One task looks at what is wanted after every change, and starts what is missing.

## Threat note: listening on the network

- *Who reaches it:* every device on the same network, and more where a router passes port 8766 on. Before, only this computer did.
- *What a stranger gets:* the device's name and id, and the person's attention, for one question at a time. Not which documents are
  here: the answer is the same.
- *What a stranger can do:* keep the eight questions full from four addresses, and ask again after a "no". Turning `listen` off is
  the way out until E18.9.
- *What nothing protects before E18.9:* all that is sent can be read on the network, the document with it. A device's id is only a claim: whoever
  learned a place's id, which every stranger is told, and has the document's id can pass for the place, and read and change the document.
- *Accepting gives* the other device this one's address and the documents both have. It gives no file and no other document.
- *What comes in:* frames are limited before anything is kept, 4 KiB for a stranger, and fuzzed. Names are shown as text on one line.
- *The key* in `device.toml` is readable by its owner only (Unix; on Windows it is as the person's folder). Whoever copies the data
  folder to another computer has two devices with one id: they never connect to each other, and each takes the other's connections.
- *The browser's side* stays on 127.0.0.1, behind the check for the program's own address (D3101).
- *No test opens a port to the network:* each names `127.0.0.1` with `--listen`, or serves without a listener for devices.

## Assumptions

- The person who accepts and the one who sees the notice may be in different windows: a notice shows in every window of the
  device but the one whose Send Document window says the same.
- An offer declined is forgotten by the pages at once; one accepted, declined or not reached is told to its sender until read.
- Sending to a place that isn't online tries its address at once, and says so when nobody answers.
- If claudia stops after Ben accepted and before the first of the document came, Ana sends it again.
- While one connection takes the place of another, in the first moment after the two became places, a part that Ana holds can look
  free to Ben, as a new connection sends the locks after the steps. What Ben types then waits, as any late claim does (D3012).
- A document without a name is "Untitled" to the other person.
- The size shown is the file's, history included.
- On Unix, half of the open files is enough for the documents, the windows and what this device dials.
- `Ctrl+Shift+Alt+J` is the last letter free for a menu entry's key; the owner is to confirm it.

## Not as in the mocks, and why

- *Mock 4, D* says "the code Ana tells you". Ben's device knows Ana's device, not her name, so it says "the code its owner tells
  you". One-time codes come with #1214.
- *Mock 5, A:* the pencil comes with #1217. While claudia serves only texts, the headline is still "Write together." and the list's
  "On this server".
- *Mock 3, D,* the hint that nobody else can open the document yet, needs the document's users. It shows once track A's sessions
  can list them (`countUsers` in `DocumentFrame.vue`).
- *Added, without a mock:* `listen = false` in place of the address; a document that could not be kept, as on a full disk; an address
  that is none, or this device's own.

## BITV

- Notices are said by a screen reader as they come, and take no focus. F6 reaches them in a document's window.
- Every control has a name and works by keyboard. When the answer comes, the focus moves to the window's first button.
- Online and not online are said in words, not by colour alone. The spinner stands still where less motion is asked for.
- *Deviation:* in dark mode, the front page's side keeps its light background under light text, "This place" with it. It was so
  before.
- Not tried with a screen reader.

## Mutants that survive

`cargo mutants` on the changed files leaves these; those that `.cargo/mutants.toml` names have their reason there:

- `way_out`, `first_of_its_own`, `computers_name`: what the computer's network and its owner give, which no test can know.
- `close_to_others`: it sets the rights again that are set already.
- `listen`: a connection gone before it was taken gives no error on Linux, where the tests run.
- `of_hex`: the bits it joins never overlap.
- `WorkingFolder::look`: whether the log says that a document has two files (see `e18-13-put-in-folder.md`).

## New dependencies

- `nix` 0.32 (MIT), on Unix, of which only the limit on open files: the standard library can't raise it, and the workspace forbids
  unsafe code of its own.
- `if-addrs` 0.16 (MIT or BSD-3-Clause): the computer's addresses, on a network that leads nowhere else. The standard library can't list them.
- `whoami` 2.1 (Apache-2.0, BSL-1.0 or MIT): what the person calls their computer. The standard library gives no name.
- `libfuzzer-sys` 0.4, in the fuzz target only.

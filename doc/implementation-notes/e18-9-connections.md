# E18.9 · Connections over TLS

Step 2, track B of `doc/notes/e18-9-architecture.md`, for #1229: what two devices send each other can't be read or changed in between, and each
proves which device it is. The decisions are D3187, and D3272 and D3273, agreed with the owner on 2026-12-29.

| Item | Where in `crates/claudia-server/src/connection` | What it is |
| --- | --- | --- |
| `NetworkBytes`, `SeenBytes` | `network_bytes.rs` | The bytes under TLS: when the last went by, and whether an older claudia speaks |
| `as_dialler`, `as_listener`, `Refused` | `securing.rs` | TLS around a stream, and why there is none |
| `secured`, `OtherEnd` | `exchange/hellos.rs` | TLS within the 5 seconds and the caps, and who is at the other end |
| `ThisEnd` | `this_end.rs` | Moved out of `exchange.rs`, which had grown too long |
| `Places::key_not_proved` | `places/links.rs` | "A different device answers" for somebody without the key |
| `NotSecured` | `claudia-encrypt`, `tls.rs` | The reasons TLS fails for, so that the server needs no `rustls` |

## Worth knowing

- *TLS hands out nothing until a record of up to 16 KiB is whole.* Were quiet (D3164) judged by what comes out of it, a slow network would look
  like a dead one. So the bytes are counted beneath. In the same way, `write_queued` flushes each item: TLS takes bytes that the network has not
  taken, and a ping could wait there unseen.
- *An older claudia is recognised before TLS answers it.* What TLS says as it gives up would look like no claudia to the older one.
- *The dialler still waits for the listener's preamble* before it names a document, so that no other version ever hears a tag.
- *A dialler is done with TLS before the listener is.* A connection that is pushed out in between sees only that it broke, and dials again at once.

- *Found and fixed on the way:* a file taken out for a moment could connect again only 30 s after it was back. While it is away, both devices
  are refused "not here" and wait their longest; only hearing that it went ends that wait. The other device heard of it from a look every 2 s,
  which could miss it, and forgot it if it came during the refusal. Now places are told right after the look at the working folder that finds
  other documents here, and the dialler notices it during a connection too. The bug was there before TLS, and showed on Windows in CI.

## Threat note

- *What somebody in between sees:* addresses, times, and how much is sent. Not the text, names, document ids or device ids; a test records a
  connection and looks for each.
- *Whoever connects can learn a device's name and id,* and nothing about documents. The id is compared before any document is named.
- *The first offer trusts who answers* (D3273).
- *Beginning TLS costs each end about 1 ms* (P-384, release build, Core Ultra 7 165H), which anybody can make a device spend. The caps limit how
  many are at it at once, not how often: `doc/open-points.md`.
- *The access key is still made from the document's id,* so whoever knows the id can recognise the document's tag, but only on a connection of
  their own as a place. #1226 ends that.
- *The key* stays in `device.toml`, as before (D3212). Whoever copies that file can pass for the device.

## The tests

- `syncing/network.rs` records everything between two devices that share a document.
- `PlayedEnd` (`connection/testing.rs`) and `Scripted` (`tests/devices/scripted.rs`) speak TLS with a key of their own. `listen_pretending`, behind
  the feature `testing` of `claudia-encrypt`, shows a key without having it; only tests turn the feature on.
- `FaultyLink` can't read TLS. The new example program `readable_link` has the keys of both test devices and hands it the frames in the clear.
  `Network` passes bytes it can't read; Ben's device can't be reached there, instead of having his port hidden.

## Assumptions

- A place with an older claudia shows "not online", as before when versions differed.
- Somebody without the key is called by the address they answer at, as nothing they say counts.
- The log no longer warns that others can reach this device: the warning was about what they could read.

## Not here

Access keys of epochs and whether a device wants the steps come in step 4 and later. The people record that names a device was not needed.

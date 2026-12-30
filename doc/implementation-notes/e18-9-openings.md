# E18.9 · Openings, signatures and chains

Part 3 of step 4 (plan: `doc/notes/e18-9-openings.md`). The decision is D3279, on top of D3274 and D3278. It is merged together with parts 2 and 4: until then the
keys were no secret then (`EpochKeys::known_to_everybody`, gone with part 4), and a test in part 4 is to fail while that function exists.

| What | Where |
| --- | --- |
| `Checks`: what stands in the clear, and signatures. `Seals`: opening and sealing | `crates/claudia-core/src/storage/{checks,seals}.rs` |
| `Keeper`: keeps only what fits; at opening, finds what doesn't (`TakenBack`) | `storage/keeper.rs`, `storage/keeper/opening.rs` |
| The lines `opening` and `take-back` | `crates/claudia-document-file/src/record.rs` |
| Both traits with the real cryptography; who opened what (`Openers`) | `crates/claudia-server/src/sealed/seals.rs` |
| Records between devices, judging, the limits on junk | `host/document_host/openings.rs` |

Without `Checks` and `Seals` the kernel keeps plain bytes, as in most of its own tests. The program always has both.

## What to know before changing it

- **Take-back goes by place, not by number:** "of this opening the first 16 steps stay". Whoever changes a file can change the ids too.
- **Two steps under one id in a file are no error of the file's.** The keeper says which one is right. Only writing a second one is refused.
- **Checking writes nothing,** so the list of documents can read a changed file. The document host copies it aside, puts right what counts places in it (`met.toml`), and writes the take-back last. A crash in between
  does it all again.
- **Ask for what the last call kept** (`just_kept`) before treating what came as kept: another under the same id may have been.
- **Who opened what is shared** between the replica and the document host. A new record is judged alone, and `Replica::openings_judged` looks again at what waited for it. Judging all of them each time took a time
  that grew with the square of their number.
- **An opening that isn't signed with the key we know** waits as long as a people record it names is missing. It may be signed with new keys (D3262). So once people can have new keys, *all* their
  keys have to be judged, not only the latest.
- **A new document's key** is used up only once somebody is signed in. The document's id is made from it.
- **What a peer can cause is logged at `debug` only,** or a device could fill the log.
- **Pruned lock entries:** the floor doesn't hold the hash of the last one pruned. After opening again, the next entry of the same opening wouldn't fit. Nothing prunes yet; see
  `doc/open-points.md`.

## Threat note

- *Somebody without a key* can't get a step kept in an opening that isn't theirs. They can bring openings of their own, up to the limits, each counted for the device that brings them.
- *Somebody who may only read, or is out,* has their steps kept and not delivered, or not counted, as before.
- *Somebody with the file* can cut the end off, or change something: less is shown, never something else. A property changes any byte of any line, with the CRC made right again.
- *An editor with a changed claudia* can split a document with two steps under one id. This is open and agreed as a pull request of its own.

## How long it takes

`cargo run --release -p claudia-server --example sealed_times`, without the disk, on the developer's computer:

| | 10,000 small steps, 1,000 openings | 100,000 steps |
| --- | --- | --- |
| Opening it locked | 0.3 s | 0.4 s |
| Signing in | 0.2 s | 6 to 8 s |
| First copy from another device | 1.6 s | 14 s |

The kernel alone needs 2.8 s for 100,000 steps in the clear. A small step takes about 280 bytes; the design had estimated 500.

## The review

Fable read the code and found eleven points; all are fixed, each with a test where one was missing. The gravest: several steps under one waiting id were counted once, so a device could fill the memory; catch-up for a connection
already let go never ended; a creating step that had come again was offered too late for a first copy; a changed *number* in a file took back the wrong lines. Two more were found while testing: a creating step that comes
during a catch-up was not offered in it, and a failed sign-in used up a new document's key.

## Mutation tests

672 faults in what this part changed: 360 noticed, 24 noticed as a test hung, 236 that don't build, 52 missed. 48 of those are noticed now, by tests
added since. Left as they are:

- a part of a catch-up that is one byte larger or smaller at its limit;
- an empty frame to other devices when the store can't give what was just made (two faults): they pass it over;
- a release that could not be stored at the end of a session: the same error comes a line later, as the saved session can't be removed either.

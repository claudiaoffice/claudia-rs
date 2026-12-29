# E18.9 · Opening ids of 128 bits

Part 2 of step 4 (`doc/notes/e18-9-sealed-file.md`). The decision is D3278. It changes the file and the protocol between devices, so it is merged together with
parts 3 and 4: then documents made before stop opening once, not three times.

- `OpeningId` (`crates/claudia-core/src/replication/dot.rs`) holds 16 bytes and is the one place that writes and reads their 32 digits: `LowerHex` and `FromStr`. The document's
  file, the program's files, addresses and the window all use these.
- In a binary format (`postcard`) it is 16 bytes as they are; in JSON it is its digits, so it can be a key of a map there.
- `random::draw_opening` draws it. In part 3 it comes from the opening's key instead, by `OpeningId::from_bytes`.
- The versions that went up: `FORMAT` of the document's file (4), `STEP_FORMAT` (2), `SESSION_FORMAT` (4), a people record's (2), `COMPOSE_VIEW_FORMAT` (2),
  `MAIN_FINGERPRINT_VERSION` (2), and the protocol between devices (1.1).
- `is_of_an_older_version` (`program/document_id.rs`) knows the shorter ids, for `places.toml` only. The folders of older documents in the data folder are left where they are and are never read.

**How the expected bytes were made.** Those the tests pin were worked out from the ones before by a script, not copied from what claudia wrote: the golden step, the CRCs of the file's lines, the
fuzzer's starting files. `vectors/make.py` makes the sealed objects.

**Mutation tests:** 57 deliberate faults in the changed code. One went unnoticed that mattered, half of an id's bits always being zero; it has a test now.

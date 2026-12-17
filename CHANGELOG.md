# Changelog

Changes to claudia's public interfaces: the protocol between the core and its clients, the protocol between peers and
the document file (CONTRIBUTING rule 5). Newest first.

## Unreleased

### The claudia program

- The program `claudia` (crate `claudia-server`, D3080) keeps a data folder, locked by `<data>/lock` while it runs
  (D3084): `<data>/settings.toml`, format 1, holds the lock times, the radius and the author's name (D3085);
  `<data>/documents/<id>/` holds one document: its store in `store/` (file format 1, D3053), its author id in
  `author.toml` and the openings not closed cleanly in `openings.toml`, both format 1 (D3082, D3074, D3086). A file of
  a newer format is refused and left as it is.
- It serves on 127.0.0.1, port 8765 by default: the web build at `/`, and `/api/docs/{id}/ws`, which for now refuses
  the upgrade with HTTP 501 (no close code; protocol 4 is unchanged) until the windows' handshake comes (#1042).

### Steps and the document file

- The id in every dot names one opening of a replica, drawn anew each time it is opened and never used again (D3074,
  #1087), not one device in one document (D3024). Its encoding is unchanged, 8 bytes, so step format 1 and file
  format 1 stay; a version vector gains an entry per opening that made a change. The kernel's `DeviceId` is
  `OpeningId`.
- Step format 1 (D3052): a sealed step is one byte naming its format, then the step encoded with `postcard`. Until
  M9 sealing is the identity (D3025). A newer format is refused. A step names the branch it was made on by a dot, main
  included: a document's first step, its creating step, comes after nothing and names main by its own id (D3055,
  #1021; amended a second time, `branch` was an optional dot with none for main), and deleting ids from an id list is
  a primitive of its own, apart from deleting characters (D3058). Reviving the characters or ids of a delete, which an
  undo does, are primitives of their own, and a step names the step it undoes (D3031, D3059).
- Lock claims and releases (P2P design, decisions 22–25; #1014): a stream of `LockEntry`s beside the steps, sealed in
  step format 1 and passed between peers; a document's store keeps them, the floor of the entries pruned, and the
  draft of a lock session. In the plain-file store: `locks/`, `lock-floor` and `draft`, framed as every file is. Steps
  are unchanged.
- File format 1 of the unencrypted store of development (D3053): a document is a folder with one file per step,
  numbered in the order appended, and one per blob; every file names its kind, its format and its length. A newer
  format is refused and the file left as it is. No migration: nothing was stored before.

### Protocol 4

- The types of protocol 4 are Rust types in `claudia-protocol` (D3014): the handshake, the 19 methods and 12 events of
  M2 and the 21 methods and 4 events of M3, as `doc/protocol/protocol-4.md` part 3 designs them. They derive the
  schema `doc/protocol/protocol-4.schema.json`, from which the web's `protocol-4.generated.ts` is generated (D3015).
  No core speaks it yet; the Python server speaks protocol 3.

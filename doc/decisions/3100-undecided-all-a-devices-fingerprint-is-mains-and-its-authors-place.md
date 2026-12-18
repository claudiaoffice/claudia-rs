---
id: D3100
title: "A device's fingerprint of a document is main's, and its author's place apart"
status: undecided
applies-to: all
date: 2026-12-18
round: "E18.2 Server shell: the test harness (#1049)"
supersedes: []
superseded-by: []
---

# D3100 · A device's fingerprint of a document is main's, and its author's place apart

The end-to-end tests tell whether devices show the same document by a fingerprint each device gives of it (Taiga
#1049). It has two parts, compared differently:

- **Main's fingerprint** (`MainFingerprint`, in `claudia-server::host`), equal on two devices exactly when their mains
  are, and compared across devices. It holds, each sorted:
  - `version`, of this shape: 1;
  - main's `heads` (the branch view's, not the history's, which spans every branch);
  - the steps of main that are `pending`, and the removals held out of main with the steps they `crossed` (D3036):
    devices with equal heads but a lock stream not yet caught up differ here, not in their text;
  - main's content as the kernel holds it: every text that is not empty, with its visible characters (paragraph
    breaks among them), every id list that is not empty, with its visible ids, and every register set, with the
    value that stands. An empty text, an empty id list and an unset register are left out. A text or register keyed
    by a thing that was removed stays in: the kernel still holds it, though no window shows it. The keys are read
    from the steps taken in, since the content lists none: a key only other branches or held-back steps name is
    empty on main, and so left out.
- **The author's place** (`author_place`): which branch this device's author works on, and whether the device is
  apart (`AuthorPlace`, the design skeleton §3.3). It is compared device by device, never across devices: after "both
  wrote" two devices rightly differ in it. It is `null` until Taiga #1063 keeps `place.toml`; what it holds then is
  #1063's to decide, with the owner.

The device answers with both parts in the clear, in JSON; the harness makes the digest of main's part (SHA-256 of its
canonical JSON) and compares digests, and prints both mains when they differ.

**Notes.** *Content as the kernel holds it, not as a window shows it:* `claudia-composes` is not a dependency of the
program yet, and the text a window is shown (`ShownText`, Taiga #1053) does not exist. When it does, it joins as a
part of its own (`shown`) beside `main`, rather than replacing it, so that main's digest keeps its meaning; that
needs a new `version`. *Pending and crossings in the fingerprint:* main's content depends on the lock stream as well
as the steps, and two devices that compare only heads and text could not tell "not settled yet" from a bug. *Parts in
the clear, digest in the test:* a mismatch then says what differs, and the program needs no hash. The register values
are the kernel's `Value` as `serde` writes it, tagged with its kind (`{"Text": "…"}`). Fable's second opinion
(2026-12-18) agreed, and asked for main's heads, the pending steps and crossings, the version, arrays instead of keys
written as strings, and `author_place` as a sibling named for `AuthorPlace`; all taken.
*Rejected:* heads only, with the content a stated gap: it would not catch two devices that apply the same steps
differently, which is what the fingerprint is for. *Rejected:* a digest made in Rust with `std`'s hasher, whose output
is not stable across Rust releases and says nothing when it differs.

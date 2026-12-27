# E18.14 · Who opens a document: the owner, and the locked state

Taiga #1215, the first half of track A in `doc/notes/e18-14-architecture.md`. The decisions are D3205 to D3207, undecided until the
owner agrees; the last four numbers kept for this task are unused.

| Item | Where | What it is |
| --- | --- | --- |
| `people` | `crates/claudia-core/src/people.rs`, `people/list.rs` | What a people record says, and the list of users, pure |
| `people_records` | `crates/claudia-server/src/people_records.rs` | Signing a record, checking its signature, a user's id |
| `sign_in` | `crates/claudia-server/src/sign_in` | Name and password to a user (`Documents::open_as`), a new document's founder, the password rule |
| `SignedIn`, `unlock` | `crates/claudia-server/src/host/document_host/signing_in.rs` | All that needs a user is in one `Option`, so that the compiler refuses to make something in a locked document |
| `Openings`, `Met` | `crates/claudia-server/src/program/openings.rs`, `met.rs` | The device's own files (D3206) |
| `roster` | `crates/claudia-server/src/window/methods.rs` | Who is in the document, for the Share window |
| The form and the Share window | `web/app/lib/document-form.ts`, `ShareDialog.vue` | The words of mock 2, board G, and the notice of mock 1 |

## What #1214 finds ready

- *New kinds of record* go at the end of `PeopleChange`. A draft of the list with the rules of D3195 and its tests, written here
  first and taken out again, is with the coordinator.
- *Judging again:* `work_out_the_people_anew` in `host/document_host/people.rs` runs at each new record.
- *A second user:* `Error::SignedInAsAnother` is built and tested in the host. The end-to-end test of "Two people on one computer"
  needs a second user.
- *Tests that #1214 changes:* the end-to-end tests with two devices, the convergence tests, the check on two VMs and the tests of
  devices in Rust sign in as Ana on every device, as she is the only user a document can have. In the browser tests that is `USER` in
  `harness/signing-in.ts`. Once Ben can be invited, they sign in as Ben on his device, and wherever `USER` stands for what the other
  window shows, it names him again.
- *Tests in Rust* get a founder with a password from `tests/signed_in`, at the cheap cost.

## Threat note

- *Who gets in:* only who opens a slot whose keys the people records name, of a first record by the author of the creating step.
- *Trying passwords:* one try at a time, about half a second each. Whoever has the file can try faster on a computer of their own,
  which only a good password prevents.
- *In memory* until the program stops: who is signed in, and an HMAC of name and password under a key of this run. The user's private
  keys are not kept; #1214 needs them to sign.
- *What this doesn't protect before E18.9:* the file is in the clear. Whoever has it can read it, and with a changed claudia write in it.
  The Share window says the first.

## Measured

A sign-in with version 1's cost takes 0.43 s on the idle development machine, in a debug build, from the hello to the answer, and
creating a document 0.46 s. The next window with the same password is welcomed in 2 to 6 ms.

## Deviations from BITV

None known. The new messages are in the form's `role="alert"`. The notice in the Share window is text with a decorative icon, and its colour
carries nothing alone.

## Assumptions

- The password rule counts characters of any script: a capital letter, a small letter and a digit as Unicode has them. It is checked
  only as a password is chosen, not as one is typed to open a document.
- The Share window shows on a device who is in the document and the notice; no form to invite, as it would do nothing before #1214.
- A document an older version made isn't listed. Who types its name is told why it doesn't open.
- Reloading a window leads to the front page, as before, where the password is typed again (#1227).
- Somebody who wrote apart on two devices of their own is told that they "also wrote", under their own name (D3207, for the owner).
- Until somebody signs in, the front page shows a document's changes as they come, but nobody is told of typing left by a crash.

## Mutants that survive

Of the 500 in the changed lines, one that no test can tell apart is excluded with its reason in `.cargo/mutants.toml`
(`HostOutput::extend`, the successor of `absorb`). Eleven make the tests wait until they are stopped, which counts as noticed.

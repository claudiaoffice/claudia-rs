# E18.14 · The base for both tracks

Step 1 of `doc/notes/e18-14-architecture.md`. Nothing changes for a person yet. The decisions are D3201 to D3203, all still
undecided. The fourth number kept for this step is unused.

| Item | Where | What it is |
| --- | --- | --- |
| `claudia-encrypt` | `crates/claudia-encrypt` | The only crate that depends on cryptography (D3192); `deny.toml` stops any other that tries |
| `KeySlotKey`, `open_key_slot`, `unused_key_slots` | `key_slot.rs` there | Making, opening and filling up key slots, for a password and a one-time code alike |
| `SigningKeyPair`, `VerifyingKey`, `SignedKind` | `key_pairs.rs` there | Signatures; a kind for people records is there |
| `DeviceKey`, `DeviceId`, `AccessKey`, `DocumentTag` | `device.rs` there | A device's lasting id, and naming a document on a connection |
| `KeptPeople` and the store's calls | `crates/claudia-core/src/storage/people.rs`, `storage.rs` | People records and key slots as bytes: add, read, drop slots |
| File format 3 | `crates/claudia-document-file/src/record.rs` | Their lines (D3203) |
| `wire` | `crates/claudia-server/src/connection/wire.rs` and `wire/` | Every message of protocol 0.2 (D3202) |
| `take_people`, `lacking_people` | `crates/claudia-server/src/host/document_host/people.rs` | Keeping and passing on people records and key slots |
| `useDocumentForm`, `DocumentForm.vue` | `web/app/lib`, `web/app/components/start` | The front page's form and signing in; `PlacesSidebar.vue` and `FrontPageNotices.vue` are the rest of the split |

## What the tracks change, and where

**Track A (#1215, #1214)**

- *Creating a document* makes no people record yet. It needs two, as agreed with the coordinator on 2026-12-26: the first makes
  the owner and names no slot, the second, signed by her, names her slot. One record can't do both, as the slot holds the first
  record's hash.
- *The step format stays as it is* in this story (the coordinator, 2026-12-26). Whether a step counts depends only on the set of
  people records a device has, as there are no role changes and no removals yet. #1214 proves with a property test that devices
  with the same records and steps judge alike, in whatever order they came. What a step's author knew comes with #1226.
- *One case needs a rule for that:* Ana's desktop confirms Ben while her laptop, which hasn't heard of it, makes him a new code. The
  set then holds a confirmation and a withdrawal of one invitation, neither knowing the other. "Void beats confirmed" doesn't
  say which counts. Open: the coordinator has put it to the owner (2026-12-26).
- *Made here:* `ConnectionSender::take_people(None, …)`, or `DocumentHost::take_people` in the host, stores and passes on. This is
  also the place to judge the history again.
- *Drop a slot* only when a record deletes it. One that no record names yet may be waiting for its record.
- *The cheap cost:* `PasswordCost::cheap()` exists in debug builds only. The program should use it only where it was asked to, as
  `cargo run` is a debug build that people keep real documents with.
- *Slow on purpose:* `KeySlotKey::derive` belongs on a thread for blocking work.
- *The tests' documents* in `tests/fixtures/documents` and those made by `claudia_file` have no people records.
- *Tests sign in* through `tests/sign_in`, `tests/new_document` (Rust), `harness/signing-in.ts` and `hello` in
  `test_window_socket.py`.

**Track B (#1216, #1217)**

- *The device's key* is drawn anew at every start in `Program::start`; `device.toml` takes its place.
- *A device hello* as the first frame is closed "no place" in `exchange/hellos.rs`; the place connection begins there.
- *Who asks for a document* is not checked: the hello's device id is there, and a stranger is to get "not here".
- *Tests connect devices* through `Device::connect_on`, `connectTo` (TypeScript) and `connect_to` (Python), all `--device` today.
  A device played by a test is `tests/devices/scripted.rs`.

## Threat note

- *What the slot protects:* everything in it, against whoever has the file but not the password. Only Argon2id slows down trying.
- *What nothing protects before E18.9:* people records and steps are in the clear, on the disk and on the network. A device id is only
  a claim. The access key comes from the document's id, so whoever knows the id can name the document.
- *Untrusted input:* people records and key slots from other devices are kept unread, within limits. Slots with a costly Argon2id are
  passed over. Junk under a user's own locator doesn't hide their slot.
- *Not our own cryptography,* but for one step: a signature is brought into its lower form by one subtraction, as is common practice.

## New dependencies

- `argon2` 0.6 (MIT or Apache-2.0), `aws-lc-rs` 1.20 (ISC, Apache-2.0 and others that `deny.toml` allows): named by D3192, both
  maintained. `argon2` brings a second version of four small crates, each with its reason in `deny.toml`.
- `unicode-normalization` 0.1 (MIT or Apache-2.0): NFC; the standard library has none.
- `zeroize` 1.9 (MIT or Apache-2.0): wipes keys from memory; it was there already.

`aws-lc-rs` needs a C compiler. On Windows it comes with the assembler's output, so NASM is not needed.

## Assumptions

- A document of format 2 is not converted, and the front page doesn't list it. Only the log says that an older version made it, until
  #1215 tells the person.
- Ends of protocol 0.1 and 0.2 don't talk to each other.
- Name and password are used as typed but for D3192's changes: the password's spaces count.
- Whoever types a one-time code has to type it as it was made; accepting small letters or a hyphen is #1214's.

## Mutants that survive

`cargo mutants` on the changed files leaves these, each for a reason:

- In `WorkingFolder::see`: they change only whether a line about a file passed over is written to the log.
- `Exchange::pass_on` and `FrameReader::frame_within` time out: the tests hang, which is how they notice.

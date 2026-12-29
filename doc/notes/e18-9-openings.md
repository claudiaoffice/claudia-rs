# E18.9, step 4, part 3: openings, signatures and chains

Dec 29, 2026 · detailed plan of the design agreed in `e18-9-sealed-file.md`

After this part every step and lock entry in a document's file is sealed, signed by its opening, and names the one before it. A person notices
nothing. The keys are not secret yet: see "Keys until part 4".

## Who does what

| | Knows | Does |
| --- | --- | --- |
| `Checks`, a trait of the kernel | How to read what stands in the clear, and to check an opening's signature | Asked by the keeper |
| `Seals`, a trait of the kernel | The keys of who is signed in, and the opening's key | Asked by the replica: opens what comes, seals what is made |
| `Keeper` | Which openings are here, and of each the hash of its last step and last lock entry | Keeps only what fits |
| `sealed/` in the server | The cryptography | Fulfils both traits |

Both are held as objects (`Arc<dyn Checks>`, `Box<dyn Seals>`), so no type gets another parameter. Without them the kernel does as today, with plain bytes and no
opening records. Its own tests and those of the document host by itself stay as they are. The program always uses the sealed ones.

```rust
trait Checks {
    /// What stands on an opening record its opening signed.
    fn opening(&self, record: &[u8]) -> Option<OpeningMark>;            // id, key, hash
    /// What stands on a step, not checked by signature.
    fn step(&self, sealed: &SealedStep) -> Option<Envelope>;            // id, last, previous, hash
    fn lock(&self, sealed: &SealedLock) -> Option<Envelope>;
    /// Whether the opening signed it.
    fn is_step_signed(&self, sealed: &SealedStep, by: &OpeningMark) -> bool;
    fn is_lock_signed(&self, sealed: &SealedLock, by: &OpeningMark) -> bool;
}

trait Seals {
    /// The record of this opening, kept before the first thing it makes.
    fn opening_record(&mut self) -> Result<Vec<u8>, SealError>;
    fn seal_step(&mut self, step: &Step<Primitives>, previous: [u8; 32]) -> Result<SealedStep, SealError>;
    fn seal_lock(&mut self, entry: &LockEntry, previous: [u8; 32]) -> Result<SealedLock, SealError>;
    /// `Opened(step)`, `NotYet` or `Never`. The author is the user of the opening's record.
    fn open_step(&self, sealed: &SealedStep) -> Opened<Step<Primitives>>;
    fn open_lock(&self, sealed: &SealedLock) -> Opened<LockEntry>;
}
```

## The keeper

- **An opening record** is kept once its signature is good and its id is not here and not dropped. It waits for nothing in this part. In part 4 it also needs the people record of its epoch.
- **A step** needs its opening's record. Then: the signature; then the step before it kept, whose hash it names. One that comes before the one before it waits in memory as today,
  its signature checked first, so that nobody can fill the memory with junk of somebody else's opening.
- **What doesn't fit is passed over:** no record, a bad signature, another hash than that of the step before. It takes no dot, isn't passed on, and the connection stays. A step
  that waited and turns out not to fit is dropped, and what waits behind it stays until its connection goes. It is not asked for anew because of that.
- **Junk** (while locked): at most 4,096 new openings, and 256 MiB of steps and lock entries of them, since the last unlock. More is passed over, until somebody signs in. Signing in starts the count
  anew, and asks every connection anew.

**At opening a file** all hashes are checked, and the signatures of only the last step and last lock entry of each opening. If a signature is bad, the one before is tried, and so on. What follows the last good one is
*taken back*: a `take-back` line says from which counter on, for the steps and the lock entries of an opening. The store then doesn't have them any more, and takes others under the same ids. The document host
treats such a file as one that went back in time (D3227). A step without an opening record is taken back as well.

## The file

| Line | Fields |
| --- | --- |
| `opening` | `id`, 32 digits; `b`, the record |
| `take-back` | `o`, the opening; `step` and `lock`, the first counter of each that is no longer here |
| `drop` | `openings`, a list of ids. Part 4 adds the people records |

`Store` gets `add_opening`, `openings`, `drop_openings` and `take_back`. A dropped opening's steps and lock entries are gone from the store and dead lines in the file. It never comes back.

## Between devices

One new message, *openings*: a list of records. **The record goes right before the first step, and before the first lock entry, of its opening**, live and in catch-up. Whoever sends step 1 has the record, and
whoever has step 1 needs none. So nothing has to be remembered about what another device has, and *have* stays as it is. A device that gets a record twice passes it over.

Dropped openings are said in *people have*, as dropped key slots are, and the other end doesn't send their steps. In this part a device takes that only as "don't send me these", and never drops one because another
device did.

The first frame of a first copy is then *openings* and the creating step.

## This device's own opening

- **The key comes first, and the id from it.** A new document's id is its creating step's dot, so `Documents::create` draws the key and hands it to the document host with the founder.
  Otherwise the key is drawn as somebody signs in. It is only ever in memory.
- **The record is written before the first step or lock entry** the opening makes, in the same call. Signing in to read leaves nothing in the file.
- `Seals::seal_step` gets the hash of the step before from the keeper, or that of the record for the first.
- A write that failed gives the same counter and the same hash before it to the next step, as today (D3050).

## Who counts

The record says whose the opening is. As somebody is signed in, each record is judged once by the people records:

| | Then |
| --- | --- |
| It opens, its user is in the records, with the key it names, and signed it | Its steps are read, with that author |
| Its user, or a people record it names, is not here | It waits, and all it made. It is looked at again when a people record comes |
| It doesn't open with the right key; the signature in it is bad; or all people records it names are here and its user is none of them | Dropped for good |

Whether what a user made counts is for `Writers` to say, as today.

**In the kernel** a step whose opening isn't judged yet is undelivered, as one that lacks a parent. `Missing` gets a third kind, the opening. `Replica::openings_judged(ids)` has them looked at again.

A locked document's list entry (its name, last change) is read with a replica that is dropped again. It opens every record without the people, as today everybody counts there.

## Keys until part 4

Epochs begin with part 4. Until then every document has one set of keys, made from its id by HKDF. So the bytes are the final ones, and every path is used and tested, but anybody can open them.
The epoch a record names is the document's first people record. This never reaches a person: parts 2, 3 and 4 are merged together. A test in part 4 fails as long as the function that
makes these keys is still there.

## Not in this part

Presence and previews (sealed in part 4, with everything that needs an epoch), acknowledgements, the saved session, the cover.

## Order of work

1. Kernel: the traits, the keeper's chains, `take-back`, openings that wait. Tested with a small signature made for tests.
2. The file's lines.
3. The server's `Checks` and `Seals`, and judging openings.
4. The message, catch-up and first copies.
5. The program uses them: creating, signing in, the list, files that went back in time.

## How it is checked

- **Same as plain** (property): the kernel's simulation of devices runs a second time with sealed bytes, and every device ends with the same text, notes and claims.
- **Any byte changed** in any line, the CRC made right again: the document shows the same or less, never something else, and gets the rest from another device.
- **Dishonest devices**, each a test: a step without a record, of another opening, signed by another, with a false hash before it, two different steps under one dot, a record in somebody else's name, 100,000 openings.
- **Crashes** between the record and the first step, and while something is taken back.
- **Time:** opening 10,000 steps of 1,000 openings, before and after.

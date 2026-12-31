# E18.9, step 4, part 3: openings, signatures and chains

Dec 29, 2026 · detailed plan of the design agreed in `e18-9-sealed-file.md` · built; `doc/implementation-notes/e18-9-openings.md` says how it is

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
    /// `Opened(step)`, `Waits(for what)` or `Never`. The author is the user of the opening's record.
    fn open_step(&self, sealed: &SealedStep) -> Opened<Step<Primitives>>;
    fn open_lock(&self, sealed: &SealedLock) -> Opened<LockEntry>;
}
```

## The keeper

- **An opening record** is kept once its signature is good and its id is not here. It waits for nothing in this part. In part 4 it also needs the people record of its epoch.
- **A step** needs its opening's record. Then: the signature; then the step before it kept, whose hash it names. One that comes before the one before it waits in memory as today,
  its signature checked first, so that nobody can fill the memory with junk of somebody else's opening.
- **What doesn't fit is passed over:** no record, a bad signature, another hash than that of the step before. It takes no dot, isn't passed on, and the connection stays. What waits is kept by dot *and* hash, so
  that a false one never keeps the right one out.
- **Junk** (while locked): from each device at most 4,096 new openings, and 256 MiB of steps and lock entries of them, since the last unlock. More is passed over until somebody signs in, when every
  connection is asked anew. It counts for each device, as one budget for all would let a stranger crowd out everybody else (D3163). A first copy has no such limit: its user accepted it from that device and can't sign in before it is whole.

**At opening a file** every hash is checked, and by signature the last step and the last lock entry that fit, of each opening. Where step 5 doesn't follow step 4, 5 is cut off first, and then 4 is checked by its signature, and so on
backwards. What follows the last good one is *taken back*. A step without an opening record is taken back as well.

- **Checking writes nothing.** It says what is to be taken back, and the keeper passes over it from then on. So the front page can read a file without leaving a trace (D3229). The document host first clears what counts positions in the file (`unjudged` and
  `together_once` in `met.toml`), and then writes the `take-back` line. A crash in between does it again. It says explicitly that something was taken back, as the last step can still be there.
- **The file is copied aside first**, once, as `<file>.damaged`. Otherwise the damaged lines would go with the next compaction. What this device wrote and never sent can't come from anybody else.
  Telling the person needs words and a mock: `doc/open-points.md`.

## The file

| Line | Fields |
| --- | --- |
| the first | also `id`, the document's, so that nothing depends on which step stands first |
| `opening` | `id`, 32 digits; `b`, the record |
| `take-back` | `o`, the opening; `record`, whether its record is taken back too; `steps` and `locks`, how many of each stay, the first in the file |

`Store` gets `add_opening`, `openings` and `take_back`. Whether a file holds the document its folder names is asked of its first line, and whether the creating step is here by its id.

**Nothing is dropped for good in this part.** An opening that is false stays undelivered. What is dropped, and how others are told, comes once with part 4, when people records can be dropped too. Its rule has to be stricter than the design says: "all
people records it names are here" isn't enough, as those before them may still be on their way. Every record back to the first has to be here.

## Between devices

One new message, *openings*: a list of records. **The record goes right before the first step, and before the first lock entry, of its opening**, live and in catch-up. Whoever sends step 1 has the record, and
whoever has step 1 needs none. So nothing has to be remembered about what another device has, and *have* stays as it is. A device that gets a record twice passes it over.

**Catch-up goes forward only.** Today the sender starts again from each *have*. As steps can be passed over now, a *have* may say nothing new, and the same part would go out for ever. So the sender goes once through its file for each
time it is asked, sends what the *have* lacks, and ends with *caught up*, whatever the other end kept. A connection whose buffer share is full is asked anew only if something it brought was kept since it was asked last.

**Limits:** a record has at most 8 KiB, and a frame 256 of them. More is malformed (D3163).

A first copy begins with *openings* and the creating step. It is checked without any key: the document's id holds the opening's id, which is made from the key that signed. Records that come before it are kept with a limit, as people records are.

## This device's own opening

- **The key comes first, and the id from it.** A new document's id is its creating step's dot, so `Documents::create` draws the key and hands it to the document host with the founder.
  Otherwise the key is drawn as somebody signs in. It is only ever in memory.
- **The record is written before the first step or lock entry** the opening makes, in the same call. Signing in to read leaves nothing in the file.
- `Seals::seal_step` gets the hash of the step before from the keeper, or that of the record for the first.
- **What was made is sent as it was stored.** Today a lock entry is sealed a second time as it is sent. That would give it other bytes and another hash than the next entry names. Nothing but `Seals` seals any more.
- A write that failed gives the same counter and the same hash before it to the next step, as today (D3050).

## Who counts

The record says whose the opening is. As somebody is signed in, each record is judged once by the people records:

| | Then |
| --- | --- |
| It opens, its user is in the records, with the key it names, and signed it | Its steps are read, with that author |
| Its user, or a people record it names, is not here | It waits, and all it made. It is looked at again when a people record comes |
| It doesn't open with the right key, or the signature in it is bad | Never delivered |

Whether what a user made counts is for `Writers` to say, as today.

**In the kernel** a step whose opening isn't judged yet is undelivered, as one that lacks a parent. `Missing` gets a third kind, the opening. `Replica::openings_judged(ids)` has them looked at again. What it delivers goes through the same routine as what comes from a device: who also
wrote, dead claims, acknowledgement, what the windows are told. Reading the history again carries what doesn't open by what stands on it, instead of failing.

A locked document's list entry (its name, last change) is read with a replica that is dropped again. It opens every record without the people, as today everybody counts there.

## Keys until part 4

Epochs begin with part 4. Until then every document has one set of keys, made from its id by HKDF. So the bytes are the final ones, and every path is used and tested, but anybody can open them.
The epoch a record names is the document's first people record. This never reaches a person: parts 2, 3 and 4 are merged together. A test in part 4 fails as long as the function that
makes these keys is still there.

## Two steps under one dot

An editor's changed claudia can make two different steps 5 and give one to Ana and one to Ben. The design says this is no worse than before. **That is wrong.** Today only that one step differs. With the chain, Ana's device never takes the step 6 that
follows Ben's 5. All that honest people write after having seen 6 then waits on Ana's device for good, and nobody is told. Only somebody who may edit can do it, but it can't be undone, not even by removing them.

*In this part:* nothing loops or fills up because of it, and the log says so. A signed step whose hash doesn't fit proves it.

*Agreed by the owner on 2026-12-29: a pull request of its own, before the story ends.* Both devices settle it alike. The step with the lower hash counts. The other side takes its own back from there, and gets the rest. It needs one more message and no
other bytes in the file, so it can come after parts 2 to 4 are merged.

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
- **300 steps the other end passes over**, standing first in the file: it still gets all others, and the connection reaches *caught up*.
- **Dishonest devices**, each a test: a step without a record, of another opening, signed by another, with a false hash before it, two different steps under one dot, a record in somebody else's name, 100,000 openings.
- **Crashes** between the record and the first step, and while something is taken back.
- **Time:** opening 10,000 steps of 1,000 openings, and taking in a first copy of 10,000 and of 100,000, before and after. Each step that comes is checked by signature.
- Pruned lock entries: nothing prunes between devices yet, and the chain would need a point to start from (`doc/open-points.md`).

## Second opinion

Fable read the plan against the code and found ten points. All are worked in above. The gravest: catch-up that repeats itself for ever, lock entries sealed twice, two steps under one dot, a creating step that is taken back, positions in `met.toml`
that shift, and one budget of junk for all. Its advice to drop nothing for good in this part is taken.

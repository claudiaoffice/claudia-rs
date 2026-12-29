# E18.1 · Ids, steps, Lamport order, version vectors, causal buffer

Task #1009, the first of the kernel (D3026). It builds the bottom of the replication layer (D3021) in
`crates/claudia-core/src/replication/`: how steps are named, ordered and delivered, before any step changes anything.

| Item               | What it is                                                                                            |
| ------------------ | ----------------------------------------------------------------------------------------------------- |
| `OpeningId`, `Dot` | The one kind of id (D3024): 128 random bits passed in (64 until D3278), and a counter from 1 without gaps; `DeviceId` until the id became per opening (D3074) |
| `Step<P>`, `Payload` | A step: id, author, time for people, parents, Lamport timestamp and a payload that says its span (D3041) |
| `Stamp`            | (Lamport timestamp, opening): the order every replica agrees on, in which a step follows its parents   |
| `VersionVector`    | For each opening, the last counter a replica has (D3029)                                                |
| `History<P>`       | Makes, receives and replays steps; holds the causal buffer, the heads and the version vector           |
| `Rights`, `AllowAll` | The rights hook (D3038); M1 allows everything                                                       |

## How it works

- **Delivery.** A received step waits in the causal buffer until it is the next step of its device and every parent
  is in the version vector; then it is delivered, and may free others that waited for it. `receive` returns the ids it
  delivered, in order. Because the steps of a device always arrive in counter order, "the dot is here" is one
  comparison with the version vector.
- **Duplicates** are steps whose first dot is in the version vector or in the buffer; they change nothing.
- **Heads** are kept as the delivery goes: a delivered step's last dot comes in, its parents go out. Since a step is
  only delivered after its parents, the result is the same in every order: the last dots no delivered step names.
- **Making** a step names the heads as parents, takes the next counter and the greatest timestamp delivered plus one
  (D3043), and delivers it on the same path as a received step.
- **Rights.** Making, receiving and replaying all run the same check, given as a parameter. A refused step is
  delivered (version vector, heads, Lamport clock, passed on) but not applied (D3042). `applied()` lists the others.
- **Replay** delivers steps in the order given and holds nothing back; the first step out of place fails, named by
  its id (`ReplayError`). It is meant for a history read back from storage (#1015).
- **Tests.** `tests/history.rs` has the cases one by one; `tests/causal_delivery.rs` has the property tests on the
  toy payload: a step's stamp is above its parents', the heads are the steps nothing follows, and a history replays
  to itself, refused steps included. That every replica ends with the same version vector, heads and applied steps,
  in any order of delivery with duplicates and with refused steps, is checked by the convergence harness
  (`tests/convergence`, #1016, `e18-1-convergence.md`), which replaced the two properties first written here. The payload of the tests is a toy that is only its span.

## Design questions

Asked of a second opinion (Fable), which agreed with each choice; the four that shape the interface are decisions.

| Question                                  | Choice                                                                    |
| ----------------------------------------- | ------------------------------------------------------------------------- |
| How a step stays generic before primitives | A type parameter with a `Payload` trait that gives the span (D3041)      |
| What a refused step is                    | Delivered but not applied, also on its author's device (D3042)            |
| Where the rights check lives              | A parameter of `make`, `receive` and `replay` (D3042)                     |
| Timestamps per step or per character      | Per step (D3043)                                                          |
| What the author is                        | `AuthorId(u64)`, a field of the step (D3041); see the assumptions         |
| What holds it all                         | `History`, not `Replica`: a replica also has content and chat (glossary)  |
| What the buffer is called                 | The causal buffer, `buffered()`: "pending" and "waiting" step mean a step held behind a lock (glossary) |
| A total order of steps now or in #1010    | Now, as `Stamp`, since the task names the Lamport order; no sorted list   |

## Assumptions

- The author is an opaque 64-bit number the host passes in, until users have keys (M9).
- Counters are 64-bit in the kernel. The protocol's `CharId` takes 32-bit counters (E18.0); M2 converts at the wire.
- A step whose first dot is taken is ignored whole, even if it uses dots beyond the taken ones, and even if its
  content differs from the step already here. Two steps with one id are an equivocation, M9's to detect by signature.
- A step whose span would count past the greatest counter ends at it, so the step is still delivered the same way
  on every replica.
- A step whose counter skips one waits for the skipped one, as if the device's previous step were a parent; it also
  takes that step out of the heads.
- Received Lamport timestamps and parents are taken as they are (D3043); an honest device makes them right. A parent
  that names a dot inside another step's span leaves that step's last dot in the heads: the same on every replica.
- A step made after a timestamp at the greatest value ties with it (`saturating_add`) rather than panicking or
  wrapping to 0. From then on every step of that document ties and is ordered by device alone, so a step no longer
  stands after its parents; convergence is unaffected, and M9's check of timestamps removes the case. A second opinion
  (Fable) preferred this to `make` returning an error (one bad peer step would stop editing) and to refusing such
  steps (against D3043).
- The time for people is whole seconds of UTC since 1970, unsigned.

## Left for later tasks

- Applying a step's primitives to the sequences and registers (#1010, #1011): so far "applied" only means "delivered and not
  refused".
- What a peer is missing (steps not in a version vector) and sealed step bytes: storage (#1015). The spike's
  `missing_for` was not ported, as no test of this task needs it; the property tests deliver every step instead.
- A buffered step that a delivered step made stale (an equivocating peer's) stays in the buffer; dropping it is M9's.
- **The causal buffer has no limit (threat).** A peer can send steps that never become ready (counters far ahead,
  parents that never exist, many parents), and they stay for good, costing memory and a rescan on every delivery.
  Coding standards §7 asks for limits on steps from peers; M2 adds them with the wire decoder (parents per step) and
  with sync, which offers a dropped step again. A cap now would drop steps with no way to get them back (Fable agreed).
- A device that comes back from storage missing its own last steps makes their counters again, and peers ignore the
  new steps as duplicates. Storage (#1015) has to make sure a device's own steps are kept before it makes the next.
- The buffer is searched again after each delivery, as in the spike: quadratic in the number of buffered steps.
  Fine for M1's tests; a per-dot index when a measurement asks for it (coding standards §14).
- The key risk of E18.1 (replicas that diverge) is left to #1016, the convergence tests; this task adds no
  `must_not_break_` test.

## Mutants

`cargo mutants` on the five files of `replication`: 54 mutants, 36 caught, 18 unviable, none missed. After the review's
fixes, on `history.rs`: 42 mutants, 27 caught, 15 unviable, none missed.

## Dependencies

`proptest` 1.12 as a dev-dependency, `std` feature only (D3040): MIT or Apache-2.0, maintained. The alternative was a
seeded generator of our own, which does not shrink.

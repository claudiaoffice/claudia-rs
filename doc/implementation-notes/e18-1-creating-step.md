# E18.1 · The creating step: main named by a document's first step

Task #1021, on top of the E18.1 kernel (`e18-1-branches.md`, `e18-1-locks.md`). It replaces the stopgap of D3055's
first version, where a step on main named no branch, with what D3036 says: main is the branch the document's first
step started. In `crates/claudia-core/src/replication/`.

| Item | What it is |
| --- | --- |
| `Step::branch` | Now a `Dot`: every step names its branch, main by the creating step's id (D3055) |
| `Step::is_creating` | Whether a step is a creating step: no parents, its own id as branch |
| `Replica::create` | Makes the creating step on an empty replica, of the primitives the domain gives |
| `History::creating_step` | The id of the creating step once delivered: the name of main and, in the kernel, of the document |
| `MakeError::NoDocument`, `HasDocument` | Making a step before the creating step is here; creating on a replica that has a document or is receiving one |
| `MakeError::Unstarted` | Widened: also a step on a branch that has no heads here |

## How it works

- **Creating.** "New document" on one device: `Replica::new(device)` (or `open` on an empty store), then
  `create(author, time, primitives, rights)`. The step has no parents and names its own id as branch; it is stored,
  then delivered checked by `rights` like any step, and returned, to be sent to the others first. Every other replica
  starts empty (`new` or `open`) and receives it.
- **What it holds** is the domain's: for a compose, the insert of the first paragraph break into its body (D3045), so
  that a new document holds one empty paragraph. The kernel knows no app's keys (D3046), so it inserts nothing itself;
  the tests and the convergence harness pass the break, and the host's "New document" (#1046) is to.
- **Which step names main.** The first step a history delivers. Causal delivery already made it a step after nothing;
  now a step after nothing is ready only as a creating step (`is_creating`) of an empty history. A second document's
  creating step therefore waits in the causal buffer and never mixes in, and no replica's main depends on the order in
  which steps arrived.
- **`Branch::Main` resolves.** A step's branch is read as `Branch::Main` when it is the creating step's id, else as
  `Branch::Id` (`History::branch_of_step`). Every branch handed to a replica goes through `Replicated::resolve` first,
  so `Branch::Id(creating step)` is main too: one view, one set of claims, one name in a saved session.
- **No step after nothing.** `Replicated::next_step` refuses a step before the creating step is here (`NoDocument`) and
  a step whose branch and merged branches have no heads (`Unstarted`): a branch named by an unknown id, `Branch::From`
  of nothing, or a branch whose only steps were refused. Before, such a step was made with no parents. A claim and a
  lock session check the same before they claim; an undo there has nothing applied to reverse (`UndoError::Nothing`).

## Tests

- `tests/creating_step.rs`: a new compose is its creating step and holds one empty paragraph; main is named by it on
  the author's replica and on one that received it, and every later step names it and comes after it; `Branch::Id`
  of it is main for steps, views, `went_on` and claims; an empty replica makes no step, merge, claim or session; a
  second `create`, also while a step waits, is refused; steps that arrive first wait for the creating step; another
  document's creating step never mixes in; a branch with no heads takes no step; a refused creating step leaves main
  with no heads; a created replica opens again with its creating step.
- `tests/history.rs`: only the creating step of an empty history comes after nothing; a history names main by its
  first step.
- Every other test gives each replica the creating step first: `tests/document/mod.rs` makes a test document on a
  device of its own, so the tests' own dots still count from 1; `tests/common/mod.rs` does the same for the toy
  histories. The convergence harness lets the first peer create the document with the first paragraph break; the
  other peers receive the creating step first, and the newcomer catches up in any order, so steps there arrive before
  the creating step and wait. It checks that every replica names main by the same creating step. The harness now
  treats a step refused as `Unstarted` like a held part: a reader whose refused step started a branch cannot go on
  there, where before its next step came after nothing.
- The golden bytes of step format 1 lost the tag of the optional branch (`tests/sealing.rs`).

## Design questions

Asked of a second opinion (Fable) before building.

| Question | Fable | Choice |
| --- | --- | --- |
| Constructors: the task's `Replica::create(device, author)` and an empty `Replica::open(device)` | `open` already reopens a store (D3050); make the creating step on an empty replica instead | `new` and `open` stay the empty constructors; `create` is a method on an empty replica, so it works with every store and cannot write a creating step into a store that has a document. It takes `time` (the kernel has no clock) and `rights` like `make` |
| What the creating step holds | The domain's primitives; a break the kernel inserts would put an app's key into the kernel and be what #1027 undoes | The caller's primitives |
| How the creating step is known | The first delivered, also told by its form; no step after nothing into a non-empty history | As Fable said; an expected document id given to the empty replica is left to the sync handshake and #1030 |
| The error on an empty replica | Not `Unstarted`, whose meaning is a claim on a branch not started | `NoDocument`, and `HasDocument` for `create`; `Unstarted` widened to a branch with no heads |
| "Document id" as a word in code | Already used in `doc/transition/5-post-quantum.md` for what relays see; M9 may want a key or hash there | Not introduced: the code says creating step; the vocabulary entry says it names the document in the kernel |

## Assumptions

- A document's id in the kernel is its creating step's dot. Whether the user-visible id, the store's folder name or
  what relays see is the same is for M2 and M9.
- The creating step is checked by `rights` where it is made, as every step is, and on every replica that receives it.
  Until M9 the rights allow everything; a refused creating step leaves main dead.
- The first dot of the creating step is also the first paragraph break's when the domain inserts one, as in the
  tests; nothing relies on it.
- `end_session` cannot meet a branch with no heads (the session checked it when it began, and a branch keeps its
  heads); were it to, the session stays saved for a later ending rather than losing its result.

## Left for later tasks

- An empty replica told which document it waits for, so that a dishonest peer's creating step cannot name main there
  (the sync handshake, #1059/#1062, and dishonest peers, #1030).
- Rights for the author of the creating step, so that it is never refused (M9).
- Characters before the first paragraph break, Enter and Backspace at the very start (#1027).
- The document's id as the store's folder name (M2, M9).

## Mutants

`cargo mutants --in-diff` on the lines this task changed in `claudia-core`'s sources (`branch.rs`, `history.rs`,
`locks.rs`, `locks/pending.rs`, `replica.rs`, `replica/errors.rs`, `replica/locking.rs`, `replica/sessions.rs`,
`replicated.rs`, `replicated/branches.rs`, `step.rs`): 108 mutants, 55 caught, 53 unviable, none missed.

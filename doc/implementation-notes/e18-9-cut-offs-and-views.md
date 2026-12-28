# E18.9 · Cut-offs and views

Step 3, track B of `doc/notes/e18-9-architecture.md`, for #1230 and #1231. Nothing uses it yet, so nothing changes for a person. The
decisions are D3268 and D3269, agreed with the owner on 2026-12-28.

| Item | Where | What it is |
| --- | --- | --- |
| `CutOff`, `CountedPart`, `WithCutOffs` | `crates/claudia-core/src/replication/cut_off.rs` | From where on an author no longer counts, put before a rights check |
| `Rights::is_cut_off` | `crates/claudia-core/src/replication/history.rs` | Which claims end with a cut-off |
| `ComposeView`, `ViewSource` | `crates/claudia-composes/src/compose_view.rs` | The text as it is now, its bytes, and which of two counts |
| `Records`, `Judge` | `crates/claudia-core/tests/convergence/leaving.rs` | Somebody cut off and let back in, in the convergence tests |

## The check that came first

*Can what a refused step inserted count as inserted and deleted at once, whatever it was?* **Yes.** Tried in `tests/refused_inserts.rs`:

| What Ben's refused step did | What the others see |
| --- | --- |
| Typed words, split a paragraph | Gone; what others typed in and beside them stays where it was |
| Inserted rows or columns | Gone; rows beside them stay in order |
| Inserted a picture somebody else moved since | Gone |
| Moved words | They stand where they were; what others typed in the moved copy stays there |
| Removed a row | It is there again |

composes can insert only words and paragraph breaks today. Rows, columns and pictures were tried with what the kernel has for them.

Two limits, both in `doc/open-points.md`:

- What others wrote *in the cells* of a refused table goes out of sight with it.
- What others typed in words that only a refused *merge* had brought in goes out of sight too, as D3209 has such a merge bring in nothing.

## Found and fixed

All three came with judging again (#1214), and none could be noticed before somebody is out:

- *Replicas came apart* when somebody had typed in a refused merge, and another merge brought the same branch in: the text depended on which
  came first.
- *Undo brought a refused value back,* as it read what a register had held before from the refused step.
- *Undo was stuck* at words that had lost their place, and nothing beneath them could be undone.

They escaped because the convergence tests refused some authors from the start, so nobody ever built on a step refused later.

## For the next steps

- *Who makes a cut-off* names every opening it has steps of, and gives `locks_after` from the user's `locks_until` (D3209).
- *The server* puts `WithCutOffs` before `Writers`, and judges again when a cut-off comes or a user is let back in.
- *A user who may edit again* needs a new opening on their device.
- *A view* is made from a history judged without the exception for the device's own user (`Writers::new(people, None)`), or two honest
  devices differ. It is out of date also when a lock entry or people record came.
- *Before comparing views,* their people records must all be known.
- *A view can be larger than 4 MiB,* the limit of a step (D3163), as it holds the whole text.

## Threat note

- *A view's bytes come from another person's device.* Reading them checks counters, so that none can make it panic, and takes no more memory
  than the bytes ask for. Whether the text is true, only an editor's device can tell.
- *What a view tells beyond the text:* D3269, "What still shows".

## New dependencies

`claudia-composes` now uses `postcard` and `serde`, which `claudia-core` uses already, in the same versions, for the bytes of a view.

## Mutants that survive

None that a test could tell apart. `cargo mutants` tried 163 changes in the changed lines on 2026-12-28, each with 24 random cases for a property
test. Ten survived. Five have tests since. The other five make a view's content again more often than needed, which gives the same
content; `.cargo/mutants.toml` leaves them out, with the reason.

## Assumptions

- A cut-off also covers what its author did in an opening while the removal had not reached them.
- The name of a document and what an import left out are not in a view: the name is on the cover (D3087, format 4).

# Rethink: the kernel (`claudia-core`)

Dec 15, 2026 · E18.1 M1, task #1008

What the Python kernel at commit 52af93e does, what worked, what cost more than it gave, and what the peer-to-peer
design changes. Sources: `packages/claudia-core` (18,100 lines, 60 modules) and its tests, the server's document runtime
(`claudia-server`), `claudia-document-file`, about 190 of the predecessor's decisions and its bugtracker. The design
was settled with the owner in a grilling on #1008 (its questions and answers are a comment there); what was agreed
is D3020–D3038.

## What the Python kernel does

**One way to change a document.** `Document.execute` (`document.py:251-337`) runs, in order:

1. The stale check: `base` must be on the active line (D49).
2. The lock check: `check_free` (D47).
3. `model.apply`, which changes the model and returns the exact inverse, or raises and leaves nothing behind. Then
   `settle`.
4. `store.append_entry`. If it fails, the step is rolled back (D2010).
5. The log, presence, the author's undo stack and the events, `CommandApplied` last.

**Order comes from one writer.** The server numbers each step `(branch, seq)` (D45, `log.py:172`) and applies
commands exactly as written. Positions are never adjusted for edits made in between; concurrent edits stay sane
only because of the ±n-word locks (D11) and fast round trips. `stale` arises only after a restore or a switch. The
replica path (`apply_entry`) exists only in tests.

**History.**
- Undo is a new step that executes the inverse. Each author's stacks are derived from the log (`history.py:78`).
- An undo walks the entries since its step, moves the inverse through them with `Command.through`, and is refused
  when a colleague's step overlaps by footprint (D2261: what a command writes and what it needs, plus what holds what
  in the document at undo time).
- Restore and switch fork the *whole* document: everybody is moved, all locks are cleared, the model is rebuilt, and
  live sessions need consent (D48, D51, D52).
- Peeks, `changes_since`, `last_seen`, scratch copies and what-if all replay onto a scratch model.
- Redaction takes about 200 of `Document`'s 1,126 lines.

**Purity.** `test_purity.py` bans I/O, randomness and app words by AST, and both clocks are injected. Ids, though, are
made in at least eight ways, none of them on the author's device:
- `wire.fresh_id`: random, checked against the ids in use;
- composes `b{n}` and `s{n}`;
- `l{max+1}` and `scheme-{max+1}`, which give a removed id out again;
- style ids that are a slug of the name;
- a counter inside each table;
- shape ids taken from the library;
- chat numbers `len+1`;
- branch names `restore-N`.

**Its interface is wider than its job.** Apps import 324 names from `claudia_core`, about 280 of them shared domain
(objects, styles, tables), not kernel. The server also reads `document.model` directly 67 times.

## What worked: keep the idea

| Idea | Evidence |
| --- | --- |
| The log is the truth; snapshots are only caches (D15) | Randomised tests show replay equals the live state, undo stacks included |
| Commands carry final values (`commands.py:9-10`) | Replay needs no clock and no randomness |
| Undo is a new step, and stacks are derived from the log | Live and replayed stacks agree |
| One footprint rule for undo (D2261) | It replaced about 70 pairwise `shifted_by` lists, about 30 of them incomplete and 33 commands with none. CODE-173 and CODE-183 (an undo erased a colleague's work) are what it guards against |
| Durable before anyone is told (D2010–D2015) | A store failure rolls the step back; frames wait for the disk |
| Purity checked by a test; clocks injected | The kernel moved behind a process boundary cheaply |
| Schema versions per command, with upcasters | Old documents open |
| Stable error codes with translatable templates | Clients branch on codes |
| Performance guards that count work, not time | They found two bugs that made a step cost as much as the whole history |
| A toy model (`testing.py:172`, `ListModel`) | Every kernel feature is tested without app code |
| Derived values (numbering labels) computed, never stored; images content-addressed; integer geometry | Every replica reaches the same result |

## What cost more than it gave

| Cost | Evidence | Instead |
| --- | --- | --- |
| Positions in commands, and four ways to move them (`through` in 27 classes, `Region.transformed`, `moved_asset`, `follow`) | CODE-57, CODE-156; fields and anchors given coarse footprints because their positions cannot be moved | Ids for everything (D3024); position keys and row and column ids |
| Whole-value text writes (`SetText`, `SetEntries`, notes, container source) | CODE-173, CODE-183 | Character operations (P2P design, decision 18) |
| Two conflict systems: regions for locks and proposals, footprints for undo | `apply_proposal` and undo decide overlap differently | One footprint per operation (D3030) |
| Document-wide branches | Consent protocol, stale-edit machinery, a full replay per restore | Personal branches (D3036) |
| `Document` as a god object, and the model as a second, unguarded interface | 1,126 lines, 67 direct reads from the server | Two layers; the kernel holds the state (D3021) |
| Checking fused with changing | `_refusal` copies the whole model to word one message | Check where made, apply total (D3023) |
| Snapshots lose undo | Opening from a snapshot empties the stacks of earlier steps | Snapshots carry undo units (D3031, D3035) |
| Derived values stored as steps, under made-up authors (`"ai"`, `"claudia-render"`) | UX-129, CODE-153 | Not steps (P2P design, decision 19) |
| Equality by serialised JSON | Region dedup in four places; follow-up detection by substring (`history.py:104`) | Typed values |
| Ids made in eight ways | CODE-56 (a reused id) | One kind of id (D3024) |
| Three colour parsers that disagree | `looks.parse_colour` returns nothing for `red`, `hsl()`, space-separated `rgb()` and 8-digit hex, which `validate_css` accepts | One parser for the CSS allow-list (M4) |

## What the peer-to-peer design changes

| Python kernel | Rust kernel |
| --- | --- |
| `Revision(branch, seq)`, numbered by the server | A `Dot` (device id plus counter), parents and a Lamport timestamp (D3024, D3029) |
| `base` checked against the active line | The step's parents are its causal past; `stale` goes for ordinary edits |
| `apply_entry` takes exactly the next revision | A causal buffer holds a step until its parents are applied; duplicates are no-ops |
| `model.apply` may refuse | Applying is total; checking happens where a step is made (D3023) |
| Undo stacks per user name, on the active line | Per user and device, against every step not in the undone step's past (D3031) |
| Restore forks for everybody, with consent | A personal branch; switching makes no step (D3036) |
| Locks: one per user, checked once by the server | Claims and releases replicated in a stream of their own; pending steps (D3032, P2P design 24–25) |
| Typing as single commands with offsets | Lock sessions: the history keeps each session's result (D3028) |
| Derived values as steps | Computed per replica (P2P design, decision 19) |
| Redaction rewrites one store | An owner-signed step every honest replica carries out (P2P design, decision 27; M9) |

## The design agreed

| Decision | In short |
| --- | --- |
| D3020 | Our own replication kernel, grown from the peer-text spike; Loro, Automerge, diamond-types, Fugue and Peritext as references |
| D3021 | Two layers: a replication layer that knows no domain, and the shared domain on top. The kernel holds the whole state as generic containers; apps lower commands and read through views |
| D3022 | A step is its command plus the command lowered into merge primitives; it carries a time for people |
| D3023 | Checking happens where a step is made; applying is total and deterministic |
| D3024 | One kind of id: device id plus counter; the device id is random, 64 bits, per device and document |
| D3025 | A step is sealed and signed when it is made; storage keeps opaque bytes |
| D3026 | M1 serves the vertical slice first; the PyO3 loop moves to M4 |
| D3027 | Offline work becomes a branch only if others went on; offer or merge is policy above the kernel |
| D3028 | Typing happens in lock sessions; the lock moves with the cursor; timings are parameters |
| D3029 | A step's parents are the heads its author had seen, plus a Lamport timestamp |
| D3030 | One footprint per operation: the conflict vocabulary for locks, pending steps, crossed removals and undo |
| D3031 | Undo per user and device; reviving tombstones; registers set back only if unchanged |
| D3032 | Lock claims are kept durably in a stream of their own and pruned once they cannot matter |
| D3033 | Concurrent inserts at one place keep the spike's rule |
| D3034 | Joining paragraphs is not a removal that crosses work |
| D3035 | The storage trait |
| D3036 | Branches in the history; crossed removals computed by every replica |
| D3037 | The same property set twice at once, online: the later Lamport timestamp wins and the loser is told |
| D3038 | A rights check on receipt, as a hook from M1 on |

## What each part of the document becomes

From the review of the model. M1 builds the primitives; the domain layer uses them from M3 on.

| Part | Becomes | Milestone |
| --- | --- | --- |
| Characters of a body text; words in a text box, a table box or speaker notes | A character sequence (one per body, box or notes) | M3, M4 |
| Paragraph | Its marker in the sequence; style, list item, language, name: a register each, keyed by the marker | M3 |
| Words' language, proposals | Marks from character id to character id (Peritext) | M4 |
| Object properties, style properties (one per CSS property), list, scheme, page setup | A register each | M4, M5 |
| Object frame (x, y, w, h, rotation) | **One** register, not five: its rules (on the slide, keep the aspect) span the values | M5 |
| Order of slides, layouts, sheets, styles, bibliography entries, objects in a stack | Position keys | M4–M6 |
| An object's holder, a style's parent | A parent register; a loop is ignored when read and becomes a branch | M4, M5 |
| Table and sheet rows and columns | Row and column ids, inserted and deleted like characters | M4, M7 |
| Cells | A register per row id and column id | M7 |
| Images; shape definitions | Content-addressed; shapes keyed by a hash of their definition, not the library's id | M5 |
| Container pictures, slow formula results, font pins | Derived, not steps | M5, M7 |

**Parts that fit none of these cleanly**, each to be decided in its milestone's rethink:
- **Fields (M4):** their data is matched to the k-th U+FFFC of a paragraph; it must be keyed by that character's id.
- **Groups (M5):** refit rewrites every sibling's frame, and the rules (at least two members, a depth of 8, no
  loops) span several values. The group's frame could be derived from its members.
- **Table merges (M4):** they are counts from a corner; corner ids (first and last row id, first and last column
  id) would follow inserts.
- **`header_rows` (M4):** a count; it becomes a role per row id.
- **Objects anchored in text (M5):** what happens to new typing beside them (D2018 against D1781) and when their
  character is deleted.
- **One-paragraph boxes (M4):** can a marker be typed into one?
- **Computes' object anchors (M7):** frozen by design (UX-53), and they cannot be both frozen and id-based.
- **Placeholder copies (M6):** their frame is copied from the layout by `settle`.
- **Container source (M5):** up to 200,000 characters held as one value.
- **Limits (M3–M7):** 500 objects, 100 rows, 20,000 characters; whether merges enforce them.

## The PyO3 loop (moved to M4, #1017)

Only `css.py` and `looks.py` fit D3016's whole-module shim:

- `styles.py`, `palette.py`, `lists.py` and `schemes.py` mix pure functions (the style fold `styles.py:231-275`,
  contrast `palette.py:158-169`, `numbering_labels` `lists.py:178-207`) with commands that must stay Python classes
  registered at import.
- Apps call `dataclasses.replace` on `StyleDef` and `Scheme`.
- 78 tests go through `Document` and the command log, and so cannot run through a shim.

When #1017 starts, two ways are open: amend D3016 with a shim that swaps single functions, or put the pure cases
(test_css has 93 parametrised cases) into JSON fixtures both languages read.

Changed behaviour to record then:
- Python's `chain()` raises on a loop of parents; the Rust fold must be total.
- `numbering_labels` numbers items at levels 0, 2, 1 as `1`, `1.1.1`, `1.1`: pin it, or change it on purpose.

## Behaviours the Rust kernel must cover

The Python tests serve as a list of behaviours, not as a harness (plan, "Where the loop does not fit"). For #1016 and
the tasks it checks:

- **Log and replay**
  - A failed command changes, logs and stores nothing.
  - A store failure means the step did not happen.
  - Replaying the history gives the identical state, undo stacks included.
  - A stale, foreign or missing snapshot changes only speed.
  - A replay failure names its step.
  - Delivery in any order gives the same state, and duplicates are no-ops (in Python: a strict order instead).
- **Cost**
  - Execute and undo do not slow down as the history grows.
  - Opening is linear.
  - Lookups are constant.
  - Guards count work, not time.
- **Commands**
  - Old schemas upcast; newer ones are refused clearly.
  - Kinds are namespaced and unique.
  - A batch inverts in reverse order.
- **Undo**
  - It is a new step naming the one it reverses.
  - My undo takes only my steps.
  - A new edit clears redo.
  - A batch is one unit.
  - Undo is refused, consuming nothing, when it would overwrite a colleague's work.
  - It is held while someone else holds the part.
  - Random interleavings by three authors replay to identical states and identical stacks.
  - The footprint truth table holds: 30 cases in `test_footprint.py` (same property, removal over part, nesting,
    spans, styles, loops in "within").
- **Locks**
  - My own program refuses a held part.
  - The owner may edit.
  - One held part blocks a whole batch.
  - An expired lock stops blocking.
  - Presence alone never blocks.
  - New: a crossing step is pending on every replica until the release.
- **Checkpoints and branches**
  - Nothing is lost.
  - No id changes.
  - Switching back and forth loses nothing.
  - Undo units and checkpoints follow the branch.
- **Looks**
  - Peeks change nothing live.
  - "Changes since" collects every later place once.
  - `last_seen` follows a thing that came and went.
- **Redaction (M9)**
  - Content is gone everywhere, snapshots and undo units included.
  - The step keeps its place.
  - Dependents are blanked the same way on every replica.

## Points left open on purpose

| Point | Where it is decided |
| --- | --- |
| How an offline branch is offered, and how "pending" and "your removal went to a branch" are shown | Mock-ups, M9 (P2P design, "Open work") |
| What counts as one undo unit inside a lock session | #1012 |
| What happens to a held lock when its holder switches branch | #1014 |
| Which step fields a viewer reads without the content key | M9 |
| Redaction: owner only (P2P design, decision 27) or also editors on their own work (D727) | M9 |
| A section move claims only the drop point (D1981) or the whole block (P2P design, decision 23) | M4 |
| Which of chat, audit, private notes and consent replicate | M2, M9 |
| `changes_since`: the catch-up goes, the "where did it change" tint stays and takes a version vector | M2 |
| Who may delete a branch, and how many unmerged offline branches are kept | M9 |

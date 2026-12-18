# E18.1 · Two kernel reads for a window's text

Task #1117, on #1052's branch (`SessionChar`). The document host keeps, per window, what that window shows
(`ShownText`) and compares it with what the window should show after every change (Q4 of
`doc/notes/p2p-cut-design-skeleton.md`). These are the kernel's two reads for "what the window should show". Decision:
D3075, undecided until the owner agrees.

| Item | Where | What it is |
| --- | --- | --- |
| `Replica::author_branch_view(branch, author)` | `replica.rs` | A branch's texts as one author sees them |
| `AuthorBranchView::text(key)` | `author_branch_view.rs` | A text, the author's hidden steps shown |
| `AuthorBranchView::hidden_steps()`, `hidden_step_of(dot)` | `author_branch_view.rs` | The author's hidden steps shown, each with its claim; the one that inserted a character |
| `Session::locked_text()` | `session.rs` | The live session's visible characters in order, by dot or local number |

## Read 1: the author's view of a branch

`BranchView` hides a pending step whose claim is not released (`Pending::Hidden`) from everyone, its author included.
The author's windows still draw it, marked as waiting (D3120). `author_branch_view` gives the branch's texts with the
author's own hidden steps shown, everyone else's hidden as before.

**How it is made.** `BranchView::build_shown_to` makes a view from the history with one difference: `is_hidden` is
false for a hidden step of that author (`is_shown_to`). Such a step is applied with its own timestamp, becomes a head,
and brings in what it had seen, as the view does once the claim is released and it is rebuilt with `Pending::After`.
Crossings do not change, since they already count hidden steps as there. Text keeps each step's own timestamp (D3063),
so the shown characters stand where the release puts them. Sets do not: they stand at the release's timestamp plus
one, not known yet, so the read gives texts only. The view is made for this once and never kept, so its heads, which
include hidden steps, never reach a step made on the branch. While the author has no hidden step on the branch, the
read borrows the kept view's content and makes nothing (`Branches::author_view`).

**Behind this replica's own claim.** A step of the author hidden behind a claim this replica made is not shown. That
claim is the live session's, and read 2 shows its stretch; showing the step too would put another device's
characters inside the stretch the session is editing. Fable found this case: Ana's laptop types inside the words her
desktop's session holds, by the same author, so the pending rule hides it (D3063 exempts only the claimant, author and
opening).

**Tests** (`tests/locks/author_branch_view.rs`), on replicas the kernel made:

- Ana and Ben claim "lo w" at once; Ana's claim wins. Ben's " red" waits behind it; Ana's " big" arrives at the same
  place. Ben's view reads "hello red big world" before the release, the same on Carl's replica, and Ben's branch reads
  the same once the release comes; Ana's replica, where her release is already, reads it too.
- Ben's view marks the four characters of " red" by his step and none of Ana's; `hidden_steps` names his step and
  Ana's claim.
- Ana's view on Ben's replica hides " red", as the branch does.
- Ben and Carl both wait behind Ana's claim: on Ben's replica, each one's view shows his own step and hides the other's.
- Ben's merge waits behind Ana's claim: his view brings in the branch it merges, as the branch does after the release;
  only the merge's own dots are marked.
- Ana's laptop types "X" inside her desktop's session: her laptop's view shows it, her desktop's does not; after the
  release both views are the branch.

## Read 2: the live session's locked text

`Session::locked_text` gives the visible characters of the locked text in order, each named as `SessionChar`: kept ones
by dot, new ones by local number. Kept characters the session removed are left out. With `before_stretch` and
`stretch_ids` (D3126), the host puts it in place of the stretch in the branch's text. `preview` is now made from it.

**Tests** (`tests/locks/locked_text.rs`): the names after typing, Backspace and Delete; and, after undo, redo and more
typing, the locked text renamed by the ending's `names` is what the history then holds there, so the window needs no
change at the release.

## Assumptions

- The author is the user (`AuthorId`), on every device and opening, as the glossary's "nobody else sees it" reads. The
  host decides which windows draw the read; D3120's "the window draws those words marked as waiting" is met by the
  typing window's, and a second window of the same author would see them too.
- Reading costs a walk through the history while the author has a hidden step on the branch. Pending steps are rare
  and end at the release; nothing was measured.

## Stacked on #1115

The branch has #1115's (`e18-1-no-hidden-anchor`) merged in. `BranchView::is_hidden` takes the history and the author
check; #1115's `hidden_behind` stays beside it, for undo on kept views, whatever the view is shown to. Since #1115,
`Replicated::keep_held` drops from a session, at its end, the kept characters its branch no longer holds, and
`end_session` returns `EndError`. Until the end, `locked_text` still names such characters: the host's comparison
after the ending removes them from the window.

## What the host (#1043, #1053) must know

- Use `author_branch_view` for the author's windows and `branch` for everyone else's text; the typing window then
  splices `locked_text` in place of `stretch_ids`, after `before_stretch`.
- A character in the author's view that the branch lacks is not always the author's: another author's step that typed
  after a hidden character shows with it. `hidden_step_of` says which characters to mark as waiting.
- A hidden merge's brought-in characters are shown but not marked by `hidden_step_of` (deferred).
- On the claimant's own replica nobody's steps hidden behind its claim are lifted; their authors' windows are elsewhere.
- When the author waits behind two claims, the first release leaves the other's steps hidden from everyone else; the
  author's view shows them all, so it changes nothing at either release.
- `ShownText` keeps provisional ids, so it lives in the host (skeleton §3.1); neither read gives positions.

## Not done here

- Marking the characters a hidden merge brings in as waiting: `hidden_step_of` names only the hidden steps' own dots.

- No view per author is kept up to date as steps come (D3075, option c): each read while something is hidden makes one.
- The kernel handbook's chapter on locks does not describe the author's view yet: #1115 changes that chapter at the
  same time, so a paragraph is better added once it lands.

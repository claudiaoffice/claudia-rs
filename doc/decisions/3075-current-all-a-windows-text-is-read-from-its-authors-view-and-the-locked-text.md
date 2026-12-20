---
id: D3075
title: "A window's text is read from its author's view of the branch and the live session's locked text"
status: current
applies-to: all
date: 2026-12-18
round: "E18.1 Kernel: two kernel reads for a window's text (#1117), for the first P2P cut"
supersedes: []
superseded-by: []
---

# D3075 · A window's text is read from its author's view of the branch and the live session's locked text

The document host keeps per window what that window shows (`ShownText`) and compares it with what the window should
show after every change (Q4 of the cut's design skeleton). The kernel gives it two reads for that, both read-only:

- **`Replica::author_branch_view(branch, author) -> AuthorBranchView`**: the branch's texts as `author` sees them. The
  author's own steps hidden behind someone's claim (`Pending::Hidden`) are shown; everyone else's stay hidden, as on
  the branch. `AuthorBranchView::text(key)` gives a text, `hidden_steps()` the author's hidden steps shown there, each a
  `HiddenStep` with every claim hiding it and the dots it shows, and `hidden_step_of(dot)` the hidden step a
  character waits with, so that the host marks it as waiting (D3120). A step shows the characters it inserts, those it
  revives (an undo of a delete) and those of the steps it brings in (a merge).
  - *The author* is the user (`AuthorId`), not the claimant (author and opening): the glossary says that nobody
    *else* sees a pending step. The author sees it on every device and after reopening, whose opening id is new
    (D3074). Which windows draw the read is the host's choice.
  - *Save behind this replica's own claim.* A step of the author hidden behind a claim this replica made is not
    shown, whatever other claims hide it too: that claim is the live session's, and the session's locked text shows
    its stretch. Ana's laptop types inside the words her desktop's session holds: the laptop's view shows the
    laptop's words, the desktop's does not.
  - *Built by the branch view's own code.* The view is made from the history with the author's hidden steps taken as
    shown: applied with their own timestamps, heads, and bringing in what they had seen. That is what the branch view
    does with them after the release, save the timestamp of sets (D3063). It is made for this once and never kept,
    and only while the author has a hidden step there; otherwise it reads the branch's kept content.
  - *Texts only.* Text keeps each step's own timestamp (D3063), so a hidden character stands where the release puts
    it, on every replica that holds the same steps. A hidden set stands at the release's timestamp plus one, which is
    not known yet, so registers are not given. Id lists would be as exact as texts, but nothing needs them yet.
- **`Session::locked_text() -> impl Iterator<Item = (SessionChar, char)>`**: the live session's locked text in order,
  each visible character by its dot when kept and by its local number when new (D3126); kept characters the session
  removed are left out. In the branch's text it stands in place of `stretch_ids()`, right after `before_stretch()`;
  those two bound the stretch also when every kept character is removed.

What holds, and what the host may not assume:

- A release of a claim that hides only this author's steps changes no text of the author's view; once the author has
  no hidden step left on the branch, the view is the branch. When the author's steps wait behind two claims, the
  first release still leaves the others hidden from everyone else, while the author's view shows them all.
- A character in the author's view that the branch lacks is not always the author's. Another author's step that
  typed after a hidden character before the claim reached it shows only with it. `hidden_step_of` says which are the
  author's own.
- A hidden delete of the author has nothing to mark: its characters are gone from the view, and nothing tells the
  host that they are gone only for this author until the release.
- The author cannot build on a shown hidden step: undoing it answers `UndoError::Held`, and typing next to or deleting
  a character it shows answers `MakeError::NotFound` (Taiga #1115), since the branch does not hold it.
  `hidden_step_of` lets the host tell in advance.
- Some of the author's hidden text can be missing from the view: a hidden step typed after a character of another
  author's step that is hidden too, behind another claim, shows only once that claim ends, as on the branch.

**Notes.** *Options for read 1.*
- (a) As above: a view made from the history, the author's hidden steps shown. Chosen.
- (b) The kept branch view with the author's hidden steps applied on top. Wrong: a sequence passes over an insert
  whose anchor is not there yet, so the order of applying counts; only rebuilding gives the release's text.
- (c) A view per branch and author kept up to date as steps and lock entries come, like the branch views. Cheaper per
  read, but more state to keep right for a case that is rare; (a) can become (c) later behind the same read, since it
  takes `&mut self` (Taiga #1122, before the load test).
- (d) Per claimant (author and opening). Simpler to state, but a window reopened after a restart would lose its own
  waiting words.

*Cost.* While an author has a step hidden on a branch, each read is linear in the history. Pending steps are rare and
end at the release; a measurement waits for the cut's load test.

*Read 2* is the smallest read the host needs: the stretch's bounds were there already (D3126). Positions are not
given; they belong to the host's `ShownText`.

*Names.* The skeleton's placeholders were "the text of a branch with its own author's pending steps shown" and "the
live session's text". `AuthorBranchView` sits beside `BranchView` and says whose view of which branch it is.
`hidden_steps` and `hidden_step_of` say "hidden", not "pending": `BranchView::pending` also lists pending steps already
released (`Pending::After`), so "pending" would have two readings here. "Waiting step" is an _avoid_ word.

*Second opinion (Fable).* Fable found no counterexample to the release's text for merges, deletes, crossings, steps
hidden on top of hidden ones, or a claim that loses. It restated the invariant for steps behind two claims (above),
found the two host assumptions that break, and found the hazard behind this replica's own claim: the author's laptop
step lifted on her desktop inside the stretch her live session edits, so the two reads would disagree. All taken. It
also suggested the names `AuthorBranchView`, `hidden_steps` and `hidden_step_of`, and the iterator for read 2.

Code: `author_branch_view.rs`, `branch.rs` (`build_shown_to`, `is_shown_to`), `replicated/branches.rs`
(`author_view`), `session.rs` (`locked_text`). Tests: `tests/locks/author_branch_view.rs`,
`tests/locks/locked_text.rs`. Implementation note: `doc/implementation-notes/e18-1-window-text-reads.md`.

Agreed by the owner on 2026-12-19, as written (decisions review).

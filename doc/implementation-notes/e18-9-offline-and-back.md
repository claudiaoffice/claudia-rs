# E18.9 · Offline and back

Task #1063, Step 4 of `doc/notes/p2p-cut-plan.md`, on top of #1060 (syncing locks) and #1044 (the typing moved onto an
offline branch). When a device counts itself apart (D3181), what it keeps of where its author works (D3183), what two
devices decide when they meet again (D3182, D3180), and how the also-wrote note survives a reload (D3184).

| Item | What it is |
| --- | --- |
| `AuthorPlace`, `PlaceBranch`, `ApartBranch`, `OtherBranch` (`program/place.rs`) | `place.toml`, read and written by `DocumentFolder::place` and `keep_place` |
| `DocumentHost::waits_to_go_apart`, `grace_over`, `device_apart`, `branches` (`document_host/apart.rs`) | Going apart, the meeting decision, the merge that waits, the place |
| `DocumentHost::caught_up_received`, `detach_connection`, `connected` (`document_host/connections.rs`) | Now give a `HostOutput`: `connected` for the windows, and the meeting |
| `Grace`, `APART_GRACE` (`host/mod.rs`) | The 1 s grace on the task's monotonic clock |
| `Sessions::go_apart`, `come_back`, `end_live`, `offline_heads` (`document_host/sessions/apart.rs`) | The typing moved between branches |
| `KnownBranches`, `OtherWrote` (`host/window_event.rs`); `host_to_protocol::branches` | Protocol 4's `branches` and `offline_branch` |
| `OtherDevices` (`web/app/lib/protocol-4/other-devices.ts`) | Asks `branches` after each welcome; notes kind main |

## How it works

- **Apart.** The core says whether it waits to go apart (met, not apart, nothing caught up); the task starts a 1 s
  timer when it begins to wait and stops it when it no longer does, and calls `grace_over`, which checks again. Going
  apart stores the place first (`from` = main's heads and the author's own pending steps), then moves and ends the live
  session (D3120), then tells the windows `connected { false, apart: true }`.
- **Started.** After each command, the finishing step stores the offline branch's first step once the typing made it.
  After a restart the place is read once recovery is done; an apart place with no `started` looks for the author's
  step that starts a branch on exactly `from`, which recovery may have made from the saved session.
- **The first have.** While apart, a connection that attaches ends the live session before it takes this end's first
  have: a session's words are in no step until it ends, so a have taken before would miss them, and two people who
  typed just before the connection came back would each count as not having written (found with #1065's browser
  scenario "both wrote while apart").
- **The meeting.** On the first `caught up` after the device was apart, the live session ends; "both wrote" is
  `!ours.includes(theirs) && !theirs.includes(ours)` on the two first haves' step vectors. Not both: the place says
  `merging` the offline branch, the typing goes back to main claiming, and `merge_if_waiting` makes the merge step,
  then and after every command, until no claim on main holds it (`MakeError::Held`). Both: the place keeps the
  started branch (or main, with no branch of its own) and the other's branch; the windows get `offline_branch`.
- **The other's branch.** Of the steps the other's first have holds and this one's lacks, the branch of the first one
  not on main, else main. Main's id is the creating step's dot, so a note of kind main never has the id `main`.
- **Connected.** `caught_up_received` and `detach_connection` tell each window `connected` when the device goes from
  not connected to connected and back; the welcome says both facts.

## Assumptions

- The note names the other person by the presence of the author of their branch's steps (#1061). Presence comes
  after a connection catches up, so after the meeting: a note told without a name is told again with it once the
  presence comes, and the place keeps the name. Until then, and for a device of an older build, it says "another
  device".
- A place file that cannot be read, or of a newer format, keeps the document closed and is never written over; one
  that cannot be written closes the document, as a failed store does (D3093, D3183).
- A device that goes apart while its merge still waits starts its new offline branch from the one waiting too, so the
  next merge brings both in.
- Work the other did on main is not noted to an author still on main: both mains converge, nothing is apart.
- The other's branch is chosen among every step the other's first have holds and this one's lacks, whoever made it:
  with two devices that is the other's work; three devices are #1064's.
- A merge the kernel refuses for any reason other than a claim or the store keeps the branch, as after "both wrote",
  for the person to be offered (#1066).
- `ping` and `snapshot` still say `main` as the window's branch; a window on a kept branch reads its own branch from
  `branches`.

## Tests

- `tests/offline/`: two document hosts linked by hand (`pair.rs`): never met, first link, apart after the grace, a
  blip, typing apart, a kill while apart, a restart; the meeting with only one writer, both, typing between the link
  and caught up, either caught up first, a kept branch apart again and after a restart, Ana killed while Ben typed,
  the merge waiting for a claim, `branches` after a restart.
- `tests/author_place.rs`: the file, its format, refusals.
- `tests/syncing/apart.rs`: over real connections, `connected` then apart after at least 0.9 s, connected again.
- `tests/window_methods.rs`, `window/host_to_protocol/tests.rs`: `branches` and the notes on the wire.
- `web/tests/protocol-4/other-devices.test.ts`: the window asks `branches`, notes kind main, keeps notes on a refusal.

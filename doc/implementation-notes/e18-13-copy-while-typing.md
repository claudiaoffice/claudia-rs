# E18.13 · A copy made while someone is typing

Task #1211 of E18.13. The architecture is `doc/notes/e18-13-architecture.md`, the decision D3228.

| Item | Where | What it is |
| --- | --- | --- |
| `came_as_a_file` | `crates/claudia-server/src/program/place.rs` | The file came from elsewhere, and the document met no device since |
| `claims_that_came_with_the_file` | `crates/claudia-server/src/host/document_host/first_meeting.rs` | The claims of people who are not there, let go at the first meeting |
| `keep_who_also_wrote` | the same file | Keeps, as their steps come, that somebody wrote in a copy too |
| `offline_start` | `crates/claudia-server/src/host/document_host/apart.rs` | Where an offline branch starts, also when the document opens again before its first step |
| `note_other` | the same file | Tells of the other's work, also a device that was never apart |

## Assumptions

- Somebody is present while their device's presence is kept (D3162). One reached only through a third device that has not passed
  their presence on yet counts as not there; their typing goes on in a new session.
- In the first second after a copy opens, before its device counts itself apart, words held in it may be refused or wait. The
  file is opened as it is found in the folder, before a window can be.

## Two connections between two devices (Taiga issue 1247)

Both devices dial, so there are two connections, and either may be caught up first. The second may attach once the first has brought
everything: by its first haves neither end lacks anything.

- **That the other wrote too** is kept in `met.toml` (`also_wrote`) as the step comes, and told when any connection is caught up, or
  at the next sign-in, but only once who is signed in is confirmed. It counts when who made it had not seen the last step made here
  before the connection attached that was the first whose other end had it. What the other end lacks says less: a first connection
  that closed for the second may have taken Ana's steps there. A refused step does not count (D3209).
- **Claims that came with the file** are those that were here before the first connection attached since the document opened,
  which is kept also once that connection is gone.

Limits, none of which loses a word:

- claudia killed between storing the step and `met.toml`, right after it, tells nobody.
- What Ben types between the two connections counts as written before the meeting if it comes over the second. So does what Ana types after a connection broke and before Ben's
  words come over the next.
- A claim that a connection brought before a restart counts as one that came with the file. Its author's typing goes on in a new
  session.

## Two connections after being apart (Taiga issue 1248)

The decisions are the amendments of 2026-12-28 to D3182 and D3207.

| Item | Where | What it is |
| --- | --- | --- |
| `ToPeer` | `crates/claudia-server/src/host/connections.rs` | The device a connection leads to, and whether it takes the place of an earlier one |
| `meetings`, `judging` | `crates/claudia-server/src/host/document_host/connections/attached.rs` | For each device, the first haves that judge the meeting |
| `keep_who_also_wrote_apart` | `crates/claudia-server/src/host/document_host/apart.rs` | Keeps in the place, as steps come, that another device wrote too |

It escaped the tests because each had one connection between two devices.

Limits, none of which loses a word:

- The two ends may judge differently when one sees the first connection break and the other sees it replaced.
- With three devices, the first of the others to be caught up decides for a user who is signed in, as before. If that is Cleo, who has
  nothing new, Ana's branch goes into main although Ben, who is still catching up, wrote too.
- claudia killed between storing the step and the place, right after it, keeps no note.

One mutant is excluded: `<=` for `<` in `keep_first_have`. A connection's first have is kept only once, so it is never compared with
itself.

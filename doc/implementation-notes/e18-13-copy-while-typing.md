# E18.13 · A copy made while someone is typing

Task #1211 of E18.13. The architecture is `doc/notes/e18-13-architecture.md`, the decision D3228.

| Item | Where | What it is |
| --- | --- | --- |
| `came_as_a_file` | `crates/claudia-server/src/program/place.rs` | The file came from elsewhere, and the document met no device since |
| `let_go_what_came_with_the_file` | `crates/claudia-server/src/host/document_host/apart.rs` | Releases the claims of people who are not there, at the first meeting |
| `offline_start` | the same file | Where an offline branch starts, also when the document opens again before its first step |
| `note_other` | the same file | Tells of the other's work, also a device that was never apart |

## Assumptions

- Somebody is present while their device's presence is kept (D3162). One reached only through a third device that has not passed
  their presence on yet counts as not there; their typing goes on in a new session.
- In the first second after a copy opens, before its device counts itself apart, words held in it may be refused or wait. The
  file is opened as it is found in the folder, before a window can be.

## Mutants that survive

`cargo mutants` on the change leaves one: `keep_last_entries` writing `file.toml` also when nothing in it changed, which changes
only how often the disk is written to.

# E18.2 · The history of a composes text

The third of three slices of E18.2 (`doc/notes/e18-2-architecture.md`; scenarios in
`doc/specs/e18-2/typing-with-history.feature`, its second rule). What Ana types gets a line in History & Chat: her name, the
time and what she did. Protocol 4 carries it as `log` and `command`. Decisions: D3109, D3119.

| Item | Where | What it is |
| --- | --- | --- |
| `StepDescription::of` | `claudia-composes`, `step_description` | What a step did to the text, read from its primitives |
| `Sequence::character` | `claudia-core` | A character by its dot, also once deleted |
| `BranchView::shows`, `Replica::history_and_branch`, `History::is_undo` | `claudia-core` | What the list of lines reads |
| `ListedSteps`, `DocumentHost::history_lines` | `claudia-server`, `host::document_host::history_lines` | Which steps have a line, in order |
| `history_to_protocol` | `claudia-server`, `window` | The lines in protocol 4's words; the time in UTC |
| `StepDescription` | `claudia-protocol`, `step_description` | The same description as protocol 4 has it |
| `HistoryLog` | `web/app/lib/protocol-4/history-log.ts` | Keeps the lines of `log` and those that come after |
| `stepWords` | `web/app/lib/protocol-4/history-words.ts` | The sentence of a line, translated |

## How it works

- **The document host** keeps the numbers of the steps that have a line. After every change it looks at the new steps and
  those still waiting, and lists the ones the author's branch shows now. `open` and `create` list what is there without
  telling anyone, so a window that attaches is not sent the whole history.
- **A line is described when it is sent**, from the step and the text's tombstones. So a name that became known since is in
  it.
- **All new lines of one change are one `StepsListed` event** inside the program. The window's task sends a `command` for
  each. All of them carry the version after the whole change.
- **The window** asks for `log` at each welcome and keeps the lines it has until the answer comes. Events that come meanwhile
  are added to the answer, each step once. When someone joins and a line has no name, it asks again. A name it showed stays
  when the device has forgotten it.

## Typing over words at the end of the text

Selecting the last word and typing over it lost the first letter; slice 2 had it already. Before the page is drawn again,
`TextEditor` compares the page's selection with the one it last put there, to see whether the person moved it. The page
still showed the old text, but the places were clipped to the new, shorter one, so an untouched selection looked moved, and
the second letter replaced the first. The comparison now takes the places as they are drawn (`one-device/paragraphs.spec.ts`).

## Assumptions and limits

- A paste gives a line for each paragraph and one for each break between them, as each is a step (D3121). Two hundred pasted
  paragraphs are about 400 lines. The owner chose to keep it so (2026-12-23).
- A line tells what is left at the end of the lock session, not each key: letters typed and deleted again are not in it.
- A time is that of the end of the lock session, by the clock of the device that made the step.
- The words are cut after 40 code points, which can split an emoji made of several.
- The wheel over the panel scrolls it, as replay is not built, and a line offers no redaction (`builtActions`).
- Replay, restoring, checkpoints and chat say "This is not in this build yet."
- The order after a restart, names of people on other devices, and more than 5,000 lines: see the limits of D3119.
- Reading `log` describes every line anew. For 5,000 lines that is one pass over the steps, with a lookup for each deleted
  character, at most 41 for a step.

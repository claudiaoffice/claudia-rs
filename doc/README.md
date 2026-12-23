# doc

The project's working memory. Agents read it instead of a chat's context.

| Where                   | What                                                                                                      |
| ----------------------- | --------------------------------------------------------------------------------------------------------- |
| `product-vision.md`     | Who claudia is for and what makes it different                                                            |
| `glossary.md`           | The shared language of the domain; changes need the owner's approval                                      |
| `vocabulary.md`         | The code's words for technical concepts the glossary does not define; added to freely, never clashing     |
| `coding-standards.md`   | How code is written, tested and checked, and what enforces each rule                                      |
| `decisions/`            | The decision log: one file per decision; its `README.md` has the rules, `ranges.md` the numbers           |
| `kernel-handbook/`      | The kernel's decisions explained in order, each with a worked example; read it before the kernel's decisions |
| `protocol/`             | The protocol between the core and its clients (protocol 4), as the reviewed design the Rust types implement |
| `specs/`                | Gherkin scenarios of user-visible behaviour, tagged `@core` or `@extended`                                |
| `implementation-notes/` | What was built and why it looks the way it does, per feature, with the assumptions made                   |
| `open-points.md`        | What is known to be missing or improvable and is no story yet; read it at the start of every story        |
| `notes/`                | Design notes, spike results, rethink notes, mock-up sources (`notes/mockups/`)                            |

What is *not* here: stories, tasks, bugs and their history. They live in Taiga.

## Taiga

Taiga is the master for the backlog. The `taiga` MCP server is signed in as the user "Claude"; the project is 1816065.

| In Taiga        | Holds                                                                                        |
| --------------- | -------------------------------------------------------------------------------------------- |
| **Description** | what and why, acceptance, open questions; about one screen. No dates, no "built", no history |
| **Tasks**       | the slices, each a piece the owner could accept on its own                                   |
| **Comments**    | what was done and why, gaps found, questions, assumptions made                               |
| **Attachments** | the mocks (PNG), on the task they belong to, or on the story when no task fits               |
| **Issues**      | bugs, sized 1 (huge) to 3 (small), with the same rules for comments                          |

**How an agent works on a story:**

1. *Start:* read the description, the tasks and all comments; set the story and its task to *In progress*. Name the
   branch after the story (`e3-13-fonts-on-import`); a branch with another name goes onto the story's *Branches* line.
2. *During:* comment only on what matters: a surprise, a changed plan, a question. For a question set the task to
   *Needs Info*, assign it to the owner and ask in a comment, in the form `CONTRIBUTING.md` ("Where the owner comes
   in") gives.
3. *End of a slice:* one comment of about ten lines (done, why this way, not done, commit). A technical task (nothing
   a person sees in the UI) is closed by the agent once its pull request is merged and CI is green. A task a person
   can try in the UI goes to *Ready for test*, with the three or four steps to try it in the running app; the owner
   closes it. Cut tasks so that what a person will notice arrives in the UI early. The owner reviews stories; once
   every task of a story is closed, set the story to *Ready for test* with what to try.
4. *Mocks:* a new or changed mock goes onto its task as a PNG in the same step, and the copy it replaces is removed;
   the task's description names it. The source stays in `notes/mockups/`. Mocks the owner has finalized go into
   `design/` as Penpot files.
5. The description is the owner's. Propose changes to it in a comment; change it when the owner agrees.

Decisions, specs and implementation notes stay in the repo; a comment sums them up in a line. Without a connection to
Taiga, give the owner the comment's text in the answer; never write history into a file.

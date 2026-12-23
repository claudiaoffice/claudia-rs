# Contributing

We develop an open-source office suite called claudia: composes, computes and creates. It is local-first and
peer-to-peer: every participant keeps a full replica of a document, and no replica is privileged. The core is written in
Rust; the web UI is written in Nuxt and runs on top of the core, in the browser and in the desktop shells.

It comes from a previous python-based server-centric version of the same suite. Goal is to keep most of the UI that is already 
copied to this project in web/.

## Repositories

| Repository                                                     | Role                                                                    | Access         |
| -------------------------------------------------------------- | ----------------------------------------------------------------------- | -------------- |
| [claudiaoffice/claudia-rs](https://github.com/claudiaoffice/claudia-rs) | This repo. All development happens here                                 | push, CI logs  |
| [claudiaoffice/claudia](https://github.com/claudiaoffice/claudia)       | The Python predecessor, read only from commit 52af93e; a reference      | read only      |

## The rules of this repository

1. **Test first (TDD).** Write the failing test, watch it fail for the right reason, make it pass with the least code,
   then clean up. A change without a test that would have caught its absence is not finished. Bugs get a test that
   fails before the fix. Coverage only goes up.
2. **Clean code.** Small functions with one job, names that say what things are, no comment that restates the code, no
   flag arguments that switch behaviour, no hidden state. Files stay under about 500 lines. Comments explain *why*; if
   code needs a long comment to be understood, change the code.
3. **Small commits.** About 500 changed lines per commit at most, each with a meaningful message.
4. **The code is the documentation.** Every public item has a doc comment, and the API reference is generated from
   them (`cargo doc`). Design decisions go to the decision log (`doc/decisions/`), not into code comments; stories,
   their tasks, bugs and their history live in Taiga; reminders, postponed work and technical debt go into
   `doc/open-points.md`.
5. **Interfaces are versioned.** A change to a public interface (the protocol between the core and the UI, the
   protocol between peers, the document file) needs a new version and a changelog entry. The protocol version is part
   of the handshake.
6. **Debt is looked for regularly.** The gate (`doc/coding-standards.md` §1) runs on every push and once a week. A
   finding is fixed or recorded: debt in `doc/open-points.md`, a bug as a Taiga issue.
7. **The kernel stays pure.** `claudia-core` does no I/O (no files, network, clock or randomness of its own) and knows
   no app. Every crate it depends on is a decision.

## How we work

1. **Idea.** Work starts with an idea, feature, decision or bug from the owner.
2. **Shared understanding.** Use `/grilling` on the goals and context until we understand each other, and
   `/domain-modeling` for notions specific to the product; they go into `doc/glossary.md` once the owner agrees. Offer
   to put the story into the Taiga backlog with a suggested id, and add it once agreed.
3. **Mocks**, when the UI changes. Mocks in SVG follow the design language of the project; UI and UX stay consistent
   across the suite (menu entries, context menus). Mocks the owner has finalized go into `design/` as Penpot files.
4. **Architecture.** Propose where what goes, with class diagrams and the reasoning behind the placement. The owner
   agrees or changes it.
5. **Specs.** Propose Gherkin scenarios of the most important things a person does with the feature, tagged `@core`
   or `@extended`, in `doc/specs`. The owner reviews them. They drive "use it before delivery". Every bug fix starts
   with a failing scenario or test.
6. **Branch and decision ids.** Suggest a branch name and a range of decision ids from `doc/decisions/ranges.md`. When
   both are agreed, commit the reservation in `ranges.md` to `main` and push it at once, so ranges never collide.

Coding starts when the owner says so. Use `/tdd` to code, and follow `doc/coding-standards.md`.

Before you show the owner any analysis or code, review it critically for logical consistency, accuracy and
completeness, remove what is not needed and simplify.

## Where the owner comes in

The owner's time goes to what only the owner can judge:

- the concepts, and edge cases in the context of their concept;
- the architecture: what is where, the seams and the protocols;
- the end-to-end test designs;
- trying every feature a person notices, as soon as it reaches the UI.

Everything else the agent decides, records (decision log, implementation note, Taiga comment) and closes. A question
to the owner names the concept section it extends; where no concept covers it yet, propose writing that concept
instead of asking the detail. Every question carries: the concept's link, a small example of what a person sees (Ana
and Ben, as in the kernel handbook), the options told by what changes for that person, and its weight. For a big or
long-postponed question, say why it was postponed and what is at stake, and never offer "agree as built" for it.

## Definition of done

Report on every point: done, or not applicable yet and why.

| Point                                                                                                     | Applies                            |
| --------------------------------------------------------------------------------------------------------- | ---------------------------------- |
| `/code-review` was run on the change and its findings were fixed                                          | always                             |
| The gate passes: format, lints, tests with their coverage floors, docs, dependency audit                  | always                             |
| `cargo mutants` on the changed files: every surviving mutant has a test or a written reason               | always                             |
| The branch has the latest `main` merged in and merges cleanly into `main`                                 | always                             |
| New user-visible text is translatable, and the translation is used in the UI                              | always                             |
| BITV deviations are listed                                                                                | whenever the UI changes            |
| The `@core` scenarios pass, and "use it before delivery" was run in the browser                           | once the web UI runs on the core   |
| Import and export to the office formats work for the feature                                              | once the formats are ported (M10)  |
| All desktop clients work with the latest core; web and desktop clients do not diverge in function         | once the shells are ported (M12)   |

Until a point applies, the work it would cover is listed in `doc/open-points.md`, with the milestone that brings it.

## Bugs, assumptions and notes

- Report bugs you find with a size from 1 (huge) to 3 (small). Fix bugs that come from your own work; log the others
  as Taiga issues.
- Put reminders, postponed work and technical debt into `doc/open-points.md`, each with when it matters; never make them
  Taiga tasks.
- List the assumptions you made about behaviour in the implementation note (`doc/implementation-notes/`) and as a
  comment on the story.
- Behaviours and key shortcuts are defined centrally in the menu workbook, `doc/notes/claudia-menus.xlsx`.
- BITV: we do not diverge from the standard without saying so.

## Merging

A pull request is one idea, small enough to review in one sitting, with its tests, docs and changelog entry. When the
owner accepts a feature, it is merged into `main` and pushed; then check the CI logs and fix the code until CI is green.
When CI is green, agree with the owner on the backlog update: the story's status, and what goes from it into
`doc/open-points.md`.

Git identity: `claudia-guy`, `hello@claudia-office.de`.

## Starting the system

`README.md` says how: build the web UI once, then `cargo run`. `cargo run -- --help` lists the flags; `--data <folder>`
keeps a trial apart from your own documents.

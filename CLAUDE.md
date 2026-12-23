# Working in this repository

claudia is a local-first, peer-to-peer office suite with a Rust core. Its predecessor was a python server model that we're replacing. This file is a map; the rules themselves are in the files it names, each stated once.

## Read first

1. `CONTRIBUTING.md`: how we work, from an idea to a merged change, and the definition of done.
2. `doc/coding-standards.md`: how code is written, tested and checked.
3. `doc/README.md`: what lives where in `doc/`, and how to work with Taiga.

## Where things are

| Path              | What                                                                                    |
| ----------------- | --------------------------------------------------------------------------------------- |
| `doc/`            | The project's working memory: vision, glossary, standards, decisions, specs, notes      |
| `doc/transition/` | The papers on the Rust transition                                                       |
| `design/`         | Mocks the owner has finalized, as Penpot files (`design/README.md` says which is where) |
| `spikes/`         | Technical demos and prototypes; the coding standards do not apply there                 |
| `crates/`         | The Rust crates of the Cargo workspace (its `Cargo.toml` is at the top)                 |
| `web/`            | The Nuxt web UI                                                                         |
| `layout/`         | The layout library the web UI lays out and prints with (TypeScript, no DOM)             |
| `tests/`          | Tests across crates and the UI: end-to-end specs, shared fixtures, conformance, golden  |

## Never without the owner

- Taiga is the master for stories, tasks and bugs. Read a story's description, tasks and comments; you may write comments directly in taiga, but not tasks or stories. You can suggest tasks or stories, the owner may create them or authorize you to create them with an agreed wording.
- Coding starts when the owner says so.
- The glossary, a story's description and the decision log change only with the owner's agreement.
- A question to the owner goes on a task set to *Needs Info*, assigned to them, with the question as a comment.

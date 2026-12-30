# Claudia coding standards

Applies to all code in this repository except `spikes/`: the Rust crates, the TypeScript/Nuxt web UI, the desktop
shells, the Python that remains (the PyO3 shims of the transition and the UserFunction API), scripts and CI.

Claudia holds people's work. When priorities conflict, they rank in this order: do not lose or leak a person's data, be
correct, be maintainable, be fast.

## How to read this document

Every standard has three parts:

- **Rule**: what we do.
- **Enforced by**: the tool, CI job or review step that makes the rule real.
- **Status**: `Enforced` (CI fails when the rule is broken), `Partial` (some of it is automated), or `Planned` (checked
  in review until automated; each Planned item is in `doc/open-points.md`).

A rule that nothing enforces will erode, so every `Planned` item is a debt item, not a wish. A status says what CI does
today in this repository, never what the Python predecessor did.

**Exceptions** are recorded where the rule is enforced (an `#[expect(…, reason = "…")]`, a `deny.toml` entry, a
per-file ignore) with the reason and the condition under which the exception goes away. An exception that changes
behaviour or architecture also gets a decision-log entry.

**Precedence**: decision log, then this document, then habit. If a decision contradicts this document, fix the document
in the same patch.

---

## 1. The gate: formatting, linting and type checking

**Rule.** One formatter and one linter per language, configured in the repo and run identically on a developer machine
and in CI. Style is never discussed in review; the tool decides.

- **Rust:** `rustfmt` (config in `rustfmt.toml`); `clippy` with the lints set once in `[workspace.lints]` of the root
  `Cargo.toml`, warnings as errors; the toolchain pinned in `rust-toolchain.toml`.
- **TypeScript and Vue:** ESLint with `--max-warnings 0`, strict type checking (`nuxt typecheck`, `strict: true`), one
  formatter chosen by decision.
- **Python** (shims and UserFunctions only): Ruff and mypy.
- **One command runs the whole gate** locally, and CI runs the same command: format check, lints, tests with coverage
  floors, docs build, dependency audit, and the checks of §3 and §8. The gate runs on Linux, Windows and macOS.
- Tool versions are pinned. A tool upgrade is its own patch, so formatting churn never hides in a feature patch.
- Every suppression carries a reason. In Rust that is `#[expect(lint, reason = "…")]`, never `#[allow]`: an
  expectation that is no longer met fails the build.
- Every public item has a doc comment (`missing_docs` is denied).

**Enforced by.** The gate command, in CI.
**Status.** actively follow

## 2. Tests

**Rule.** Tests are part of the definition of done and are written with the code, not after it.

- **Specs first for user-visible behaviour.** Before coding, the behaviour is written as Gherkin scenarios in
  `doc/specs`, in user language and without selectors, tagged `@core` or `@extended`, and reviewed by the owner.
  Tests are written against the approved scenarios. New e2e tests are written in typescript, old python-based e2e tests are transferred when behavior becomes available.
- **Tests check behaviour, not implementation details.** They assert truths that stay true under safe refactoring.
- **Must not break.** Every story has at least one test of its key risk, marked with the story's id:
  - **Rust:** the test's name starts with `must_not_break_`, and its doc comment begins
    `Must not break: E7.11. The key risk of …: …`. `cargo nextest run must_not_break` runs them all.
  - **Gherkin:** the tag `@must-not-break:E7.11` on the scenario.
  - **TypeScript (vitest):** `[must not break: E7.11]` in the test's title; `vitest -t "must not break"` runs them.
  - **Exception:** the owner may close a story without such a test on purpose. The story's description in Taiga then
    has the line `**Must not break:** none - <reason>`. A story is exempt or has a marked test, never both.
- **Every bug fix starts with a failing scenario or test.** The patch notes give a one-line reason it escaped: spec gap,
  missing test, or test passed but wrong.
- **Copies converge.** The kernel and every engine have property tests (`proptest`) in which several replicas make
  random edits, exchange them in random order, and end identical.
- **Mutation testing.** `cargo mutants` runs on the files a patch changes. A surviving mutant gets a test, or a written
  reason if it is equivalent.
- **Shared invariants suite.** Every object type passes the same generic scenarios: rendered exactly once, can be
  clicked into and typed in, survives reload, visible to a second person, undo/redo and a history entry,
  export/import round trip, reachable by keyboard alone, no console errors.
- **Test pyramid.** Many fast unit tests, fewer integration tests, and a few journey tests that run against the real
  core and web UI (Playwright, Firefox first). Journey tests fail on console errors and assert DOM counts; screenshot
  baselines are kept to a few. Gherkin is used only for user-visible behaviour, not for internals.
- **Coverage floors per crate and package** (`cargo llvm-cov`, vitest) are stored in the repo and may only go up. A new
  crate starts with a floor no lower than the lowest existing floor.
- **Deterministic tests.** No real network, no wall clock, no unseeded randomness, no sleeps as synchronisation.
  Property-test regressions are committed. A flaky test is a size-2 bug: fixed or deleted within one week, never
  ignored.
- Before a patch is delivered, the author runs the "use it before delivery" journey against the real running core and
  web UI, looks at the result, and states in the patch notes what was verified and what could not be run.

**Enforced by.** `cargo nextest`, `proptest`, `cargo mutants`, the coverage ratchet, Playwright, review of the
scenarios, a check that every done story has a marked test or an exemption.
**Status.** actively follow

## 3. Crates, boundaries and layering

**Rule.** Crates have explicit boundaries and a small public surface. Dependencies point one way, there are no cycles,
and items are private unless they must be public.

- Layering, from bottom to top: the kernel (`claudia-core`); the parts that several apps share
  (`claudia-page`); the engines (`claudia-composes`, `claudia-computes`,
  `claudia-creates`); the services (search, language, fonts, typesetting, rendering, AI); the formats (import and
  export); security (cryptography, the document file); the local server that hosts them; the desktop
  clients, each with that server in its own program (D3321). A crate depends only on
  crates below it. Engines do not depend on each other; what two engines need moves into a crate below them.
- `claudia-core` does no I/O and knows no app (CONTRIBUTING rule 7).
- The UI (web and desktop shells) talks to the core only through the versioned protocol. It never reaches into the
  core's internals.
- Behaviour exists once. Logic that every client needs lives in the core, or in one shared TypeScript library, never
  copied per client. This is how web and desktop clients stay identical in function.
- Layout and pagination are written once and run without a browser DOM, so the core can use them for printing and PDF
  export.
- Platform-specific code lives in clearly named modules and never leaks into shared code paths.
- `unsafe` is forbidden (`#![forbid(unsafe_code)]`) except in crates listed with a reason in the decision log.

**Enforced by.** `cargo xtask layering`, a step of the gate, which compares the dependency graph of `cargo metadata` with the
layers in `crates/xtask/src/layering.rs`; `cargo xtask mappings`, another step, which refuses patterns in the mapping
crates that pass over a field (D3242); for TypeScript an equivalent boundary rule in the linter (not built yet).
**Status.** follow

## 4. Versioned interfaces and compatibility

**Rule.** Public interfaces are versioned and documented, and breaking changes are deliberate.

The interfaces in scope are: the protocol between the core and the UI, the protocol between peers, the document file
format, the format of steps and history, the protocol to the AI server, and the shared catalogue of translatable
strings.

- Semantic versioning. The protocol version is part of the handshake, and each side states which versions it supports.
- One source for types: the Rust types derive their JSON Schema (`schemars`), and the web UI's types are generated from
  it. Neither side writes the other's types by hand.
- A file carries its own format version. A reader that meets a newer version than it supports refuses cleanly; it never
  opens and rewrites the file.
- **Before the first stable release**, breaking changes are allowed, but each one is recorded in the decision log and
  the changelog, and migrating old documents is not required.
- **From the first stable release**, deprecation follows three steps: announce (docs and changelog), warn (runtime
  warning), remove. At least one minor release separates the steps. Any change to the file or history format ships
  with a migration and tests that use fixture files from every released version.
- Reference documentation is generated from the code (`cargo doc` for Rust, TypeDoc for TypeScript). The docs build
  fails on warnings.

**Enforced by.** Docs build in CI; schema generation checked for drift; compatibility tests with fixtures; review.
**Status.** follow.

## 5. Readable code

**Rule.** Write code to be read: small functions, honest names, comments that explain why.

- Each function does one thing.
- Every new name, in code, tests, notes and decisions, starts with one question: **is this a concept the glossary
  defines?** If it is, use the glossary's word, and none of the words listed under _avoid_ for that concept. If it is
  not, it is a technical concept: use its word from `doc/vocabulary.md`, or add one there in the same patch. A
  technical word is never a glossary word used for another concept. A new domain concept goes into the glossary, with
  the owner's agreement, in the same patch; a technical one needs no agreement.
- Size and complexity are limited by the linter, not by taste: clippy's `too_many_lines`,
  `cognitive_complexity` and `too_many_arguments`, with project maxima in `clippy.toml`.
- No commented-out code and no dead code. Unused code is deleted, not suppressed.
- Prefer deep modules: a small, stable interface hiding a lot of behaviour, over many shallow pieces that leak their
  internals.

**Enforced by.** clippy, rustc's `dead_code`, review; review asks the naming question for each new name in the
diff.
**Status.** follow.

## 6. Errors, logging and privacy

**Rule.** Handle errors explicitly and consistently, and never let diagnostics break the privacy model.

- **One strategy per language.** Rust: each crate has its own error type, and functions that can fail return
  `Result`. `unwrap`, `expect` and `panic!` are for tests and for invariants whose breach is a bug, each with a reason.
  A panic is caught per document and never takes other documents down. TypeScript: typed error results at the
  protocol boundary. No silently swallowed errors, and no error used as control flow across a crate boundary.
- **Validate at every boundary**: messages from the UI, steps from peers, imported files and AI output. Steps from
  peers and AI output are untrusted input; AI output is applied as recorded commands under the rights of the person
  who asked.
- **Retry only what is safe.** Only idempotent operations are retried automatically, with a cap and back-off.
  Everything else surfaces the failure.
- **User-facing errors** are translated, say what happened and what to do next, and never show internals. The core
  returns an error kind and its parameters; the UI turns them into words.
- **Structured logs** (`tracing`) with spans that follow a request through the core, the workers and the AI server.
- **Logs never contain**: document content, passwords, keys, or names and identifiers that people outside the
  document's members must not see. Diagnose with ids and metadata, not content.
- **Audit events** (every export including PDF and print, role changes, key rotation, redaction) are recorded as a
  separate stream, not mixed into diagnostic logs.

**Enforced by.** clippy (`unwrap_used`, `expect_used`, `panic`), review, tests that assert audit events, a log-content
test that runs the journeys and scans the logs for planted secrets and names.
**Status.** Planned (the log-content test is the most valuable first step).

## 7. Security and dependencies

**Rule.** Security and dependencies are a standing practice, not a release-time check.

- Never commit secrets. Secret scanning runs in CI.
- **No homemade cryptography.** Only vetted crates and published constructions with test vectors. Any change to the
  document file, key slots, key derivation, signing or authentication needs a short threat note in the implementation
  note and a second look in review.
- **Imported office files and steps from peers are untrusted input.** Parsers apply limits (size, nesting depth,
  decompression ratio), do not resolve external entities, and never execute macros or fetch external resources.
- Dependencies are locked (`Cargo.lock`, `package-lock.json`). Advisories are scanned automatically and fail the build.
- Each allowed advisory exception names the advisory and the condition for removing it.
- **Adding a dependency** needs a line in the patch notes: why it is needed, what the alternative was, that it is
  maintained, and that its licence fits the licence of the component using it. Fonts and other assets follow the same
  rule. Code copied from another project keeps its notice in each file and in the third-party notice.
- Release builds are made only by CI, never by hand.

**Enforced by.** `cargo deny` (advisories, licences, banned and duplicate crates, sources), `npm audit`, a secret
scanner, parser-limit tests, review.
**Status.** follow.

## 8. Decision records

**Rule.** We record decisions and the reasoning behind them, because "why did we do it this way?" comes up constantly.

- Every decision is one file in `doc/decisions/`, named `<id>-<status>-<applies-to>-<short-description>.md`. Status is
  `undecided`, `current`, `blocking` or `superseded`. Applies-to is `creates`, `computes`, `composes` or `all`.
- Decision id ranges are handed out in `doc/decisions/ranges.md` before work starts, and the reservation is pushed to
  `main` at once (CONTRIBUTING, step 6).
- A decision that was only discussed counts as made once it is written up. Written-up happens in the patch that
  implements it; a feature is not done while its decisions live only in a chat.
- A superseding decision links to the one it replaces, and the old file's status changes to `superseded`.
- Code that exists because of a non-obvious decision cites the id in a comment, for example `// D251`.

**Enforced by.** Review, and a check in the gate: file names follow the pattern, no number is used twice, every number
comes from a handed-out range or is imported from the predecessor (`imported-from`), and every `D<n>` cited in the code,
in a story or in another decision exists; a number below 3000 that is not here is the predecessor's.
**Status.** follow.

## 9. Technical debt

**Rule.** Pay down technical debt continuously, and measure it so it cannot grow unnoticed.

- **Ratchets, not targets.** Each metric has a recorded baseline and may only improve: coverage floors, surviving
  mutants, complexity maxima, unused dependencies, CI wall time and test runtime. A regression fails the build; a
  baseline is lowered only in a patch that explains why.
- **Reserved capacity**: at least one in five backlog items per milestone is debt reduction or tooling.
- Debt found while working goes into `doc/open-points.md` with when it matters, not into a comment or a Taiga task. A bug is
  a Taiga issue.
- Duplication, unused code and slow code are checked on a schedule, not only when someone notices.

**Enforced by.** The coverage ratchet, `cargo mutants`, `cargo machete` (unused dependencies), the weekly CI run.
**Status.** follow.

## 10. Change workflow

**Rule.** Work arrives as small, reviewable patches and `main` stays releasable.

- Work happens on a feature branch that includes the latest `main`. The last step before delivery is merging the
  latest `main` into the branch and checking that it merges cleanly.
- Commit messages are in the imperative and cite the story or decision id.
- Every patch carries: its decision-log entries, the implementation note, the updated spec, the assumptions made, the
  bugs found (with size), and a statement of what could not be run.
- The definition of done is in `CONTRIBUTING.md`. Every patch is reviewed against this document before it is merged.

**Enforced by.** Review, branch protection, CI.
**Status.** follow.

## 11. Internationalisation

**Rule.** All user-visible text is translatable from the first line of code.

- The gettext `.po` files are the single source of truth for interface text and short tooltips. The web UI's catalogue
  is generated from them at build time and never edited by hand.
- No literal user-visible strings in code. Sentences are never built by concatenation; use placeholders and plural
  forms.
- Layouts tolerate longer text (German is routinely 30% longer than English). The locale is a client-side setting,
  detected by default and changeable in Config.
- A feature is not done while any of its menu entries, labels, tooltips or error messages is untranslated.

**Enforced by.** A CI check for missing or stale catalogue entries and for literal strings in UI code.
**Status.** Planned.

## 12. Accessibility and UI consistency

**Rule.** The three apps and all clients behave as one product, and everyone can use it.

- BITV 2.0 is the target. Conformance is judged by principle, and every patch lists where it diverges from the
  standard.
- Everything is operable by keyboard. Information is never carried by colour alone. Controls expose accessible names;
  decorative objects are marked decorative.
- Menus and shortcuts come from the menu workbook and are identical across apps and clients, in the native menu bar,
  the web menu and the context menus. Every menu entry has a shortcut. If a new entry does not clearly belong
  somewhere, the owner is asked.
- UI follows the GNOME Human Interface Guidelines and the project design language. Web UI is checked in Firefox as well
  as Chromium.

**Enforced by.** Automated accessibility checks inside the Playwright journeys; a script that compares the menus in
code with the workbook; review.
**Status.** Planned.

## 13. Data integrity and document compatibility

**Rule.** A person's document is never lost, corrupted or silently changed.

- Writes are atomic (write a temporary file, then rename, or use a transaction). A crash at any point leaves the
  previous valid state intact.
- History is append-only. The only exception is redaction, which is itself recorded.
- A merge either keeps everybody's work or becomes a branch that someone decides about. Nothing is dropped silently.
- **Import and export are core features.** Each supported format (OpenDocument and the MS Office formats) has
  round-trip tests, and a feature is not done until its import and export are tested.
- Where import cannot keep something, the person gets a report of what was lost; content is never dropped silently.
- A corpus of real-world documents is kept as test input, with anonymised or permitted files only.

**Enforced by.** Convergence property tests, round-trip and corpus tests, crash-injection tests on the write path.
**Status.** Planned.

## 14. Performance, scale and determinism

**Rule.** Behaviour is deterministic and has measured performance budgets.

- **Determinism.** Every document renders identically on every copy. Pagination does not depend on browser layout.
  Layout is checked with golden tests, not by eye.
- **Budgets.** Each feature states its performance budget for an empty, a typical and a huge document, and a CI check
  protects the hot paths (open, type, scroll, recalculate, export, sync).
- **Execution.** CPU-heavy work never blocks the async runtime: it runs as a blocking task or in the worker pool. Steps
  on one document are applied by one writer; independent documents proceed independently; background results are
  checked against the current state before they are applied; interactive work has priority over background work.
- Optimise only with a measurement, and put the measurement in the patch notes.

**Enforced by.** Golden layout tests, benchmarks on the hot paths, load tests before release.
**Status.** Planned.

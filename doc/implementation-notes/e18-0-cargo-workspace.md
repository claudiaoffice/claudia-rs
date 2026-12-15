# E18.0 · Cargo workspace and the gate

The workspace and the one command that checks a patch: `cargo xtask gate`. Decisions D3000–D3004 (proposals).

## What there is

| File                  | What                                                                                     |
| --------------------- | ---------------------------------------------------------------------------------------- |
| `Cargo.toml`          | The workspace: crates in `crates/`, `spikes/` excluded, shared package fields and lints  |
| `rust-toolchain.toml` | The pinned toolchain, 1.100.1 (D3001)                                                    |
| `clippy.toml`         | Hard limits for size and complexity; tests may unwrap and panic (D3002)                  |
| `rustfmt.toml`        | 120 columns, stable options only                                                         |
| `deny.toml`           | Advisories, licences, duplicate crates and sources (D3004)                               |
| `coverage.toml`       | Line coverage floors per crate (D3003)                                                   |
| `.cargo/config.toml`  | The `cargo xtask` alias                                                                  |
| `crates/xtask`        | The gate (D3000), the coverage floors and the decision-log check                         |

`crates/xtask/hints/clippy.toml` holds the soft limit of 60 lines; the step "readability hints" runs clippy with it in
`target/hints` and lists the functions over it without failing the gate. It relies on `too_many_lines` being on, which
the pedantic group of the workspace lints does.

`crates/xtask/src/`: `gate.rs` says which steps run in which order; `runner.rs` runs them (programs as child
processes, the two own checks in-process); `coverage.rs` reads the llvm-cov summary and the floors;
`decisions/` reads the log (`repo.rs`) and checks it (`mod.rs`, with `file_name.rs`, `front_matter.rs` and
`citations.rs`). The key risk of the story has its test: `must_not_break_the_gate_runs_every_check_of_the_standards`.

## How the decision-log check reads citations

A citation is `D` and one to four digits, with no letter, digit, underscore or `#` on either side, so colours such as
`#D35450` are not read as one. `D3000–D3019` or `D3000-D3019` is a range, not a citation. Only numbers from 3000 up
must exist: lower ones belong to the predecessor, whose log is not imported. Handed-out ranges are read only from the
rows of the table in `ranges.md`, so prose there that names a range hands nothing out. Searched are `.rs`, `.md`,
`.toml`, `.ts`, `.vue`, `.py` and `.yml` files, also when they are not valid UTF-8, except in `node_modules` and hidden
folders wherever they are, and in `target`, `spikes`, `design` and `crates/xtask` (whose tests cite made-up decisions
on purpose) at the root. So prose that names the boundary writes "below 3000", not "below D3000".

## Assumptions

- A cognitive complexity of 15 and 6 arguments are a first guess (D3002); the length limits, soft 60 and hard 100, are
  the owner's.
- A summary left from an earlier run must never count: when the tests fail, the coverage floors fail unchecked.

## Dependencies added

| Crate        | Why                                       | Alternative                            | Maintained, licence                |
| ------------ | ----------------------------------------- | -------------------------------------- | ---------------------------------- |
| `serde`      | Reading the coverage summary and floors   | Hand-written parsing of JSON and TOML  | Yes (serde-rs), MIT or Apache-2.0  |
| `serde_json` | The summary `cargo llvm-cov` writes       | as above                               | Yes (serde-rs), MIT or Apache-2.0  |
| `toml`       | `coverage.toml`                           | Floors in JSON, harder to read by hand | Yes (toml-rs), MIT or Apache-2.0   |

The front matter of decisions is read by hand: the subset used is a few `key: value` lines, and a YAML crate would be
a larger dependency than the code it saves.

## Tools a machine needs

rustup (it installs the pinned toolchain), and `cargo install --locked cargo-llvm-cov cargo-nextest cargo-deny`;
`cargo-mutants` for the mutation check of the definition of done.

## Review and mutation check

`/code-review` found eight points; six were fixed with a test each (the two that mattered: a prose range in `ranges.md`
counted as handed out, and hex colours were read as citations). Open: the owner's agreement to D3000–D3004, and two
commits above 500 lines (most of the first is the generated `Cargo.lock`).

`cargo mutants` on the crate: 226 mutants, none missed. Six time out: they change the offset arithmetic in the citation
scanner so that it stops advancing, and the tests hang instead of passing, which is the failure they should cause.

## What could not be run

- The gate ran on Linux only. Windows and macOS come with the CI task of E18.0; the code avoids shell syntax and
  writes paths with `/` (backslashes in the coverage summary are read too, tested).
- There is no CI yet, so "a pull request that breaks the gate fails CI" is not shown. Locally, a throwaway crate with
  bad formatting and an undocumented public function failed format, lints, tests, doc tests and docs.

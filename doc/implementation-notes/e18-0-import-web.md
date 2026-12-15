# E18.0 · web/, layout/ and tests/e2e/ imported

The three folders came from `claudiaoffice/claudia` at commit 52af93e with their history (871 commits, authors and
dates kept): `git filter-repo --path web/ --path layout/ --path tests/e2e/` on a fresh clone at that commit, merged into
claudia-rs with `--allow-unrelated-histories`. Before the merge the filtered history was searched for keys and tokens
(none) and for files over 500 KB (none).

## What differs from the task

- **`layout/` came along**, at the top level as in the source: `web/` installs `@claudia/layout` from `../layout`
  (agreed with the owner).
- **`tests/e2e/` is here but does not run.** It imports 13 Python packages of the source and starts
  `python -m claudia_server`; the black-box task of E18.0 cuts those ties (agreed with the owner).

## Shared fixtures

Nine tests of `web/` and `layout/` compared the TypeScript side with the Python source by reading files out of it:
font pins, cases of number formats and chart moves, the menu-collapse fixture, the help on searching, and the sine
table that `layout/tests/turning.test.ts` parsed out of `turning.py`. Those files are now in `tests/fixtures/` (its
README lists each one, where it came from and who reads it); the sine table and the turning cases became
`kernel/turning.json`. The Rust crates read the same files when they are built. Five Selawik fonts (220 KB, SIL OFL
1.1) are among them, because they have no download URL of their own.

## CI

Three jobs in `.github/workflows/gate.yml`, after the source's: **web** (`npm ci`, `nuxt prepare`, lint, unit tests
with coverage thresholds, `nuxt typecheck`, build), **layout** (typecheck, tests, TypeDoc) and **npm audit**. Node 22,
as in the source.

The source ran `npm audit` inside its Python gate script. Here it is `cargo xtask npm-audit` (D3000: the repository's
own checks are in xtask): every folder in `npm-audit.toml` is audited, an advisory not allowed there fails, and an
allowed one that npm no longer reports fails too, so the exception is removed. Two are allowed, with the owner's
agreement: GHSA-g3hv-75wg-m249 and GHSA-c859-jr93-m5j4, in minimatch 10 through TypeDoc in `layout/` (the latest
TypeDoc needs minimatch 10, every 10.x is affected, and 11 breaks it; TypeDoc only reads our own sources and is not
shipped). In `web/`, `npm audit fix` moved minimatch to 11.0.13 in the lock file.

## Checked

`layout/`: types, 307 tests (one skipped: it needs librsvg, as in the source), docs. `web/`: lint, 209 test files with
3,042 tests within the coverage thresholds, types, build, also from a clean install. `cargo xtask gate` and
`cargo xtask npm-audit` pass; `cargo mutants` on the new xtask code: 40 caught, none missed.

## Not done

- `design/generator` still names the source's Python environment for its PNGs (`uv sync`, in `design/README.md`); its
  paths to `web/` are unchanged and right.
- `web/e2e/` (scripts that walk two people through each app) needs a running server, like `tests/e2e/`.
- The web checks are npm scripts in CI, not part of `cargo xtask gate`; coding standards §1 wants one command. Whether
  the gate should call them is a decision still to make.

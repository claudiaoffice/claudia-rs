# E18.2 · The claudia program

Task #1041, the first of the first P2P cut's program track, after the architecture note
`doc/notes/p2p-cut-architecture.md` (agreed with the owner, Taiga #1078). It builds the crate `claudia-server` and its
binary `claudia`: the command line, the locked data folder, the settings, what the program keeps beside each
document's store, logs, and the web server with a placeholder for the documents' route. It writes the
note's agreed points as D3080–D3085, and proposes D3086 for a document's folder, undecided until the owner confirms
it.

| Item | Where | What it is |
| --- | --- | --- |
| `CommandLine` | `program::command_line` | `--data`, `--port` (8765), `--author-name`, `--device` (repeated), `--listen` (127.0.0.1:8766, #1059), `--web` |
| `Program`, `run` | `program` | Starts: locks the data folder, reads the settings; serves until Ctrl-C (D3080) |
| `DataFolder` | `program::data_folder` | Locked by `<data>/lock` (D3084); its settings; a document's folder by id |
| `Settings` | `program::settings` | `<data>/settings.toml`: lock times, radius, the author's name (D3085) |
| `DocumentFolder` | `program::document_folder` | The author id, a new opening id, the list of openings not closed cleanly (D3074, D3082, D3086) |
| `web::router` | `web` | The web build at `/`; a missing path without an extension (the client's own, `/admin`, `/docs/x`) gets its `index.html`, a missing file with one (`/missing.js`) a 404; `/api/docs/{id}/ws` refuses the upgrade with HTTP 501 for now |
| `Error` | `error` | The program's errors; the lock's says what to do |

`window`, `documents`, `host` and `connection` are absent: they come with #1042, #1043 and #1059, which build on
`Program`, `DataFolder::open_document` and `DocumentFolder`.

## How it works

- **Start.** `main.rs` parses the command line and calls `program::run`, which sends the logs to the standard error
  (level info, coloured only on a terminal), starts the `Program` (locks the data folder, reads or writes the
  settings), binds 127.0.0.1 at the port, logs `listening` with the address, and serves until
  Ctrl-C, whose handler is in place before `listening` is logged. An error ends the program with its message on the standard error and a failing exit code.
- **The lock.** `<data>/lock`, opened and locked with `File::try_lock`, held in `DataFolder` for the program's life.
  The system releases it when the program ends, a crash included; the file is never deleted, as another program may be
  waiting on it.
- **A document's folder** (D3086). `DataFolder::open_document(id)` accepts an id of ASCII letters, digits, `-` and `_`
  only, so a URL's id can name no other folder, and opens `<data>/documents/<id>/` as a `DocumentFolder`:
  1. reads `author.toml`, or draws an author id and writes it, before anything else is made there;
  2. reads `openings.toml`, the list, empty when missing;
  3. draws a new opening id, again while it is on the list.

  `add_this_opening` puts this opening on the list, on the disk before it returns, once only; the document host calls
  it before its first claim (D3074). `remove_openings(&[…])` takes openings off it in one write, after recovery
  released their claims (#1045). `file()` names the document's file, `document.jsonl`, and `session()` the saved
  session beside it, for the document host to open (D3087, D3088, #1098; `store()` named `store/` before);
  `DocumentFolder` never opens the store, as the document host alone touches it.
- **Files.** Every file the program writes names `format = 1` first; a newer format is refused (`Error::NewerFormat`)
  and the file left as it is, one the program did not write is refused (`Error::Corrupt`), never replaced. Ids are 16
  hexadecimal digits in strings, as TOML's integers are signed. Writes are atomic: `<name>.tmp`, flushed, renamed,
  the folder flushed; every folder made on the way is flushed into the one that holds it. A temporary file a crash
  left is never read, and the next write of its file overwrites it.
- **The author's name** stays out of the logs: `Settings`' `Debug` leaves it out and `CommandLine` has no `Debug`.
  Nothing logs a path or a document's id.

## New dependencies (coding standards §7)

All are maintained by their projects (tokio-rs, clap-rs, rust-random, toml-rs) with releases this year, and pass
`cargo deny`; MIT, or MIT or Apache-2.0, which fit GPL-3.0.

| Crate | Licence | Why | The alternative |
| --- | --- | --- | --- |
| `tokio` 1.54 | MIT | The runtime, sockets, the signal, later channels and timers (transition plan) | `async-std`, given up by its makers; threads by hand, for hundreds of sockets |
| `axum` 0.8 | MIT | The web server, later its `WebSocket` (#1042); `http1` and `tokio` only | `hyper` alone, with routing and the upgrade by hand; `actix-web`, its own runtime |
| `tower-http` 0.7 | MIT | Serving the web build (`ServeDir`); `fs` only | Files served by hand: types, ranges, paths that climb out |
| `tracing`, `tracing-subscriber` | MIT | Logs, as coding standards §6 asks; `fmt` and `ansi` only, no filter from the environment | `log` and `env_logger`, without spans |
| `clap` 4.6 | MIT or Apache-2.0 | The command line, with help and errors; `derive`, `help`, `usage`, `error-context` | Arguments read by hand, without help |
| `getrandom` 0.4 | MIT or Apache-2.0 | Author and opening ids from the system; already in the tree (`rand`, `zip`) | `rand`, more than needed |
| `toml` 1.2 | MIT or Apache-2.0 | The settings and the program's files; already used by `xtask` | JSON, which people edit badly |
`axum`'s `ws` feature is left out until #1042 uses it. It brings `tungstenite` 0.29, which is on `rand` 0.9 while the
rest of the tree is on `rand_core` 0.10 and `getrandom` 0.4, so #1042 will need `deny.toml` to skip `getrandom@0.3`,
`rand_core@0.9` and `r-efi@5`, until `axum` moves to `tungstenite` 0.30, which is on `rand` 0.10.

## Assumptions

- **One author per device** in the cut: a document's folder keeps one author id. Several users on one device (M9)
  would key it by user.
- **The author's name**: the command line's wins over the settings file's for that run, and is not written to the file.
  A new settings file has no name; an empty name means none given, and what presence shows then is the web client's.
- **The settings** carry the pause besides idle, longest and radius (D3069 makes it the host's), and refuse what cannot
  work: a zero, or idle longer than longest. The radius is in words, 5 by default; nothing reads it yet (#1051).
- **127.0.0.1 only.** The program serves windows on this computer. Where it listens for other devices is #1058's and
  #1059's; `--device` addresses are kept as given, as text.
- **The documents' route** refuses the upgrade with HTTP 501, "not in this build", a placeholder that touches no
  protocol: protocol 4 keeps protocol 3's close codes (D3005), so no new close code is added. #1042 replaces it with
  the `hello` handshake. (The coordinator's call; a close code 4501 was built first and taken out.)
- **Document ids** are checked for their alphabet only; Windows' reserved names (`CON`, `NUL`, …) are #1046's to
  rule out when it chooses the form.
- **No program run id here.** D3161 superseded D3083 in part: the program run id is drawn per run and document, by
  `documents`, so `Program` draws none; the document host's task (#1043) draws it.
- **Without `--web`** nothing is served at `/`, so the programs of #1042's and #1059's tests need no web build.

## Tests

- `tests/document_folder.rs`: a restart keeps the author and draws a new opening (must not break); an opening not
  closed cleanly is listed after a restart (must not break), once only, and removed openings stay removed; the store's
  folder; files of a newer format refused and left as they are; files the program did not write refused; the files'
  exact text. In the module: an opening id on the list is drawn again.
- `tests/settings.rs`: defaults written, short times read, a value left out, unknown settings, times that cannot work,
  a newer format.
- `tests/data_folder.rs`: a second program on one data folder is refused (must not break), and allowed once the first
  ends; a new data folder; a document's folder; ids that could name another folder.
- `tests/program.rs`: the command line's name wins; the devices are kept.
- `tests/web.rs`, over real sockets on 127.0.0.1: the web build at `/`, its page for a path of the client's, a 404 for a
  missing asset, a 404 without a build, the documents' route refusing an upgrade with 501.
- `tests/claudia.rs` runs the binary: it says where it listens, and a second one on its data folder fails with the
  lock's message; without `--data` it said what is missing (since E18.2's `e18-2-start-and-create.md` it takes the system's folder, D3096); on Unix, Ctrl-C (SIGINT) ends it cleanly.
- In `program`: it serves until its stop completes, in the process, because Windows cannot send another program a
  Ctrl-C; a stop that cannot be set up is said; the Ctrl-C handler can be put in place on every system. `run_until`
  and the reading of the program's files are not generic, so that one test covers the code every caller runs: the
  coverage floor holds on Windows too, where the binary is killed rather than interrupted and leaves no profile.
- Mutants: the Windows Ctrl-C handler is excluded in `.cargo/mutants.toml`, because mutants run on Linux, where it is
  not compiled; the same mutant of the Unix handler does not build.

## Second opinion

Fable, before the code: the store in `store/`; two TOML files with a format and hex ids; a small copy of the atomic
write rather than the store's, whose error is the store's; `add_this_opening` without an argument and idempotent,
`remove_openings` of many in one write, a struct from `open`, a redraw if the id is on the list; a new author for a
folder without one, never a refusal; `<data>/lock` rather than the settings file. All followed. For the
placeholder route Fable preferred a local close code 4501, or plain HTTP 501 if allowed; the coordinator chose 501.

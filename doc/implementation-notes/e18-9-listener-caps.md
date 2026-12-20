# E18.9 · Caps on the listener for devices

Task #1131 of story E18.9, from #1059's code review, after the owner's answer of 2026-12-20 (decisions walk-through):
the caps are settings in the program's settings file, 64 open connections and 8 still in their hello by default; the
excess is refused and logged. Written up as D3186.

| Item | Where | What it is |
| --- | --- | --- |
| `ListenerCaps` | `connection::caps` | The two caps, 64 and 8 by default; `new` refuses caps that would refuse every connection |
| `Admissions`, `Admitted`, `InHello`, `CapReached` | `connection::caps` | The room left under the caps: a semaphore each; a connection admitted holds a unit of each, and a refused one none |
| `listen`, `log_refusal`, `refuse` | `connection::dialling` | Admits each connection taken, or logs and refuses it in a task of its own, 8 at once at most |
| `Side::Listener { in_hello }` | `connection::exchange` | The listener's end carries its room among those in their hello through the hellos, given back however they end |
| `[listener_for_devices]`, `Settings::listener_caps` | `program::settings` | `open` and `in_hello`; read only when they would let a connection in |
| `Connections::start(…, caps, …)` | `connection::dialling` | Takes the caps; the program passes the settings' |

## Assumptions

- "Still in their hello" counts from the moment the listener takes the connection until the hellos are done, whether
  they succeeded or not: the preamble, the dialler's hello and the listener's answer.
- Connections this device dialled are not counted: they are its own diallers, one per document and address.
- A refusal says "limit", the closing D3163 already uses for a broken limit, so that an honest dialler waits 30 s
  (D3164). No new closing reason, so the peer protocol does not change.
- In-hello caps larger than open ones are refused as the settings are read, as they could never be reached.
- Refusing writes the closing and reads until the other end closes, within 1 s, so that the closing is not lost to the
  reset a drop with unread bytes causes; 8 refusals at once at most, past which a connection is dropped at once. Both
  numbers are the program's own.

## Tests

- `connection::caps::tests`: the defaults, which caps are refused, and the room given back as a connection leaves its
  hello and as it closes; a refused one takes none.
- `connection::dialling::tests::capped`, over real sockets: a connection over the in-hello cap is refused "limit" until
  one says hello (`must_not_break_…`); one over the open cap is refused until one closes (`must_not_break_…`); a
  refused dialler that sent its hello still reads the closing; past 8 refusals at once, one is dropped without a byte.
- `tests/settings.rs`: the section is written with the defaults, read, defaulted value by value, and refused when it
  would refuse every connection or names a key it does not know.

## Mutation testing

`cargo mutants --in-diff` on the changed lines, with the crate's unit tests and `tests/settings.rs`: 24 mutants, 14
caught, 5 unviable, 5 missed, each with its reason; the last two are excluded in `.cargo/mutants.toml`:

- `Program::serve_connected` replaced by `Ok(())`: only one line of it changed; `tests/program.rs`, left out of the
  run as it is slow, serves through it.
- `log_refusal` replaced by `()`: the log line is checked by hand (below), as no test captures `tracing` output yet.
- `> 0` in `refuse`'s reading loop, as `==`, `<` or `>=`: reading less or longer only changes whether a reset may
  take the closing, and how long a refusal holds its room, within 1 s; neither shows on loopback without a test on
  the wall clock (coding standards §2).

## Bugs found

- Size 3, fixed here: the first version dropped a refused connection right after one write, which on a dialler that
  had already sent its hello resets the connection and can lose the closing (found by `/code-review`).
- Size 3, not ours: two tests fail when the tests run as root, as in the cloud container, because root reads a file
  whose permissions forbid it: `tests/settings.rs` `a_settings_file_the_program_may_not_read_is_refused_and_kept` and
  `tests/failing_stores` `a_document_whose_failed_create_could_not_be_removed_is_refused_at_the_next_start`.

## What could not be run

- The web UI is not touched; the caps have no user-visible text.
- The log line is checked by hand, not by a test: the crate has no test that captures `tracing` output yet. Run by
  hand: the program with caps 3 and 2 in its settings logged `a connection from another device was refused: as many
  as the cap are in their hello address=127.0.0.1:41042 cap=2` for the third of three silent connections, which
  read the preamble and the closing "limit" (kind 10, reason 6) and then the connection's end; caps of 3 open and 5
  in their hello stopped it at start, naming the settings file.

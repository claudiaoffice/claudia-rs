# E18.2 · The document host's core answers in one output and runs its own follow-ups

Task #1144 of the first P2P cut, after D3094, which the owner agreed on 2026-12-19 in the code-architecture talk.
Before, the core answered in more than one way, and the follow-up steps were left to whoever called it. The thin task
routed what the device made to the connections, and `refresh` was written by hand at the end of nine methods. Now
every command of `DocumentHost` gives one `HostOutput { windows, connections }`, beside its answer where it has one,
and ends with one private finishing step. A refactor: nothing changes per channel. Across channels, what was made now
reaches the connections before the windows' events instead of after them, and, when a window falls behind, one
`Steps` event can split in two ("Found while building"). One gap closes: a hand-over in `look` or `undo` is settled.

| Item | Where | What it is |
| --- | --- | --- |
| `DocumentHost::finish`, `ShownTextChange` | `host/document_host.rs` | The finishing step: settle, refresh each window's shown text, route what was made |
| `DocumentHost::attach(now) -> (Attached, HostOutput)` | `host/document_host.rs` | Attaching ends with the finishing step too |
| `HostClosed { store_failed, output }` | `host/document_host.rs` | Closing's connections' events are in `output`; `HostClosed::connections` is gone |
| `DocumentHost::settle` | — | Gone: no caller settles; `receive_lock` and every other command settle in `finish` |
| `made_to_connections`, `to_connections` | `host/document_host/connections.rs` | Private to the core (`pub(super)`) |
| `HostOutput::made` | `host/document_host/sessions/host_types.rs` | A record only, until Taiga #1060 (D3094's notes) |
| `HostTask::send`, `deliver` | `host/mod.rs` | Connections' events, then windows'; a window that fell behind comes back in as `detach` |
| `HostTask::made_here` | — | Gone: the thin task reads no `made` |
| `AttachedWindow::look`, `attached_window` | `host/attached_window.rs` | Moved out of `host/mod.rs`, to keep it under 500 lines |

## How it works

- **One finishing step** (`finish`, D3094). Each command does its own part first. That part delivers what it takes in
  or makes, as the kernel stores and delivers every step and lock entry (D3050). Then `finish` runs, in D3094's
  order:
  1. It settles: a live session whose claim lost ends, its window told `named` and `waiting` (D3102).
  2. It refreshes each window's shown text, after the renames the output's `named` events tell (Q4, D3120).
  3. It routes what this device made to every connection subscribed, sealed as stored, after what the command passed
     on itself.
- **When the text is compared** (`ShownTextChange`). A refresh compares every window's whole text. `look`, `tick`,
  `attach` and `close` change the text only by what the device makes, so they say `OnlyByWhatIsMade`, and with
  nothing made and no window told `named` the comparison is passed over (`renames_or_made`). `refresh_if_made`
  looked at what was made only, so an ending whose write failed, which can tell a window `named` with nothing made
  (`Sessions::failed`), left that window's renames untaken until the next comparison. Every other command says `Any`, with the
  window's request as the cause for `replace_text` (D3011). The variant is required, so a new command cannot forget
  the refresh; the cheap variant has to be chosen on purpose.
- **`receive`** sets its connections' events first: the steps passed on, then the haves it asks anew for (D3163).
  `finish` appends what settling made after them, the order the thin task sent them in before.
- **`close`** forgets every window's shown text before it finishes, as every window is let go. So the ending changes
  no window's text, and closing's output tells no window anything, as before. Its result goes to the connections in
  `HostClosed::output`, which the task sends without waiting (`send_last`).
- **The thin task** sends each connection its events, then each window its events (D3005: the events go before any
  answer). A window whose channel is full or closed is detached through `DocumentHost::detach`, an ordinary command.
  What the detach gives is sent the same way, round after round, until no window falls behind. A connection that
  fell behind is dropped as before (`ConnectionChannels::send_to_connections`).
- **The time.** Every command takes `now`, as settling may end a session, whose result is stamped. `attach` takes it
  too, for that reason alone.

## Decisions

- **D3094** (current): unchanged in meaning. Its notes now say what is built, why `made` stays until #1060, and that
  every command takes `now`. The connections' bookkeeping (`attach_connection`, `keep_first_have`, `catch_up`,
  `caught_up_received`, `detach_connection`) and `select` make no step and end no session, and answer as before; whether
  D3094's "every command" covers them is left to the coordinator, not written into the decision.
- No new decision.

## Second opinions (Fable)

One round, on six questions, 2026-12-19:
1. **`made`**: keep it as a record until #1060, which removes it. Keeping it for good contradicts D3094's "not part
   of the output". Removing it now would leave the lock sessions' tests unable to read the claims and releases.
2. **The refresh hint**: keep it. Always refreshing would look the same but costs a comparison per `look` and per
   second of a live session. It would also surface stale state at different moments.
3. **`attach`**: bring it in, with `now`, finishing with `OnlyByWhatIsMade`, which keeps it provably as before.
4. **`detach_connection`**: leave it as is. It is not listed, it makes nothing, and the rest of the connections'
   bookkeeping is outside the shape too. Bubbling window events through `ConnectionChannels::detach` would cost more
   to undo.
5. **`close`**: forget every window's shown text before finishing, or the typing window would get a text event for
   provisional ids becoming real, with no `named`.
6. **The thin task**: each connection's order is unchanged. Two caveats, both under "Found while building".

## Assumptions

- **Settling where it was not done before** (`look`, `undo`, `detach`, `shown_text_now`, `device_apart`, `attach`,
  `close`) is a no-op. A claim loses only when a foreign claim comes in through `receive` or `receive_lock`, which
  settled already, or when a claim begun or handed over is born lost. A hand-over in `look` or `undo` now ends
  such a session at once (see "Found while building").
- **Nobody needs `made` outside the core and the tests**: the thin task, the window and the connections do not read it.

## Tests

- The core's tests go through `HostOutput` alone. Two tests move from the thin task into
  `document_host/connections/tests/one_output.rs`:
  - `what_a_command_makes_goes_to_the_connections_in_its_output`: `detach` ends the session, and the result goes to
    the connection in `detach`'s output, the release in `made` only.
  - `what_closing_makes_goes_to_the_connections_in_its_output`: the same for `close`, with no window told.
- `must_not_break_one_receive_delivers_refreshes_settles_and_passes_on` now also checks that the lost session's
  result goes to both connections, after Carl's step to Ben. The thin task used to route that step, so the test could
  not see it.
- The thin task keeps its tests of delivery and falling behind (`host/tests.rs`): a window that fell behind is
  detached and told so, and its session's result reaches a subscribed connection, but no lock entry does. Before, this
  test read the result and the release from what `deliver` returned. Now it reads the connection's channel, and the
  core's `detach` test checks the release. Also kept: the timer, and a connection's step reaching a window.
- The integration tests call `attach(now)`. `Device::attach_shown` checks that attaching gives an empty output.
- New: `a_claim_handed_over_in_a_look_that_is_born_lost_ends_its_session_in_that_look` (`tests/lock_sessions/`,
  reusing the failing stores' Carl and Ana) and `the_text_is_compared_after_something_made_or_a_rename_only`
  (`document_host/tests.rs`), both under "Found while building".

## Found while building

- **One `Steps` event can become two** (Fable). Before, the thin task routed everything a command made, together
  with what detaching a fallen-behind window made, in one `made_to_connections` call: one `Steps` event per
  connection. Now each command routes its own, so a connection may get the same steps, in the same order, in two
  events. This happens only when a window falls behind while a session ends. The connection then sends two frames
  where it sent one, and takes one more place in its channel. The other end takes steps in one by one either way.
- **A hand-over in `look` or `undo` was not settled** (Fable; size S, fixed by the finishing step). `due` may hand
  the live session over inside `look` and `undo`, which makes a new claim. The lock sessions' note says a claim
  handed over can be born lost, and `tick` and `replace_text` settled after it, but `look` and `undo` did not, so
  such a session ran on until the next tick. Now every command settles, and it ends in the same output.
  `a_claim_handed_over_in_a_look_that_is_born_lost_ends_its_session_in_that_look` (`tests/lock_sessions/`) pins it:
  Ana's claim beats Carl's while it lasts, and the claim the hand-over makes, stamped after Carl's, loses at birth.
  Without the settle in `finish`, it fails.
- **A rename with nothing made was not taken in** (review; size S, fixed). See "When the text is compared" above.
  `the_text_is_compared_after_something_made_or_a_rename_only` checks the guard.

## Left open / not done here (draft Taiga tasks in the final report)

- **`made` goes with #1060.** Once lock entries reach the connections, remove `HostOutput::made` and read the lock
  sessions' tests from the connections' events (D3094's notes). For #1060's description.
- **`detach_connection` outside the shape.** It returns the haves it asks anew for as a list of connections' events.
  Whether D3094's "every command" covers the connections' bookkeeping is a question for the owner.

## Mutants excluded

- `replace renames_or_made -> bool with true`, and `replace match guard renames_or_made(&output) with true in
  DocumentHost<S>::finish`: after a command that made nothing and told no window `named`, the text changed in no
  window, so comparing anyway finds what each window holds already and sends nothing, only slower. Nothing
  counts in-memory work yet (`.cargo/mutants.toml`).

## What could not be run

Everything named in the definition of done was run (see the final report).

## Interface change

`DocumentHost::attach` takes `now` and returns `(Attached, HostOutput)`. `DocumentHost::settle` and `HostClosed::connections`
are gone, and `made_to_connections` and `to_connections` are private to the core. The thin task, the window and
the connections ignore `HostOutput::made`. Nothing changes in protocol 4 or the connections' frames.

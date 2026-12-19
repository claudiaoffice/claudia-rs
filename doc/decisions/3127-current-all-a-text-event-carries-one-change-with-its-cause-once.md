---
id: D3127
title: "A text event carries one change: its operations in order, and its cause once"
status: current
applies-to: all
date: 2026-12-19
round: "E18.3 composes: text, text methods and events (#1053)"
supersedes: []
superseded-by: []
---

# D3127 · A text event carries one change: its operations in order, and its cause once

The data of protocol 4's `text` event is `TextEventBatch { cause?: RequestId; operations: TextEvent[] }`: one change
of the text, by anyone, as the id operations that make it, in the order they apply. A client applies them together.
`cause` is the request's `id` when a request of this connection caused the change (D3011), said once for all its
operations; it is left out for anyone else's change and for one that no request caused, such as a lock session's
release. A text event carries no version: the version a client has reached changes with the next `command` event or
answer.

The document host sends `WindowEvent::Text { cause, operations }`, the differences between what a window holds and what
it should show (the design skeleton's Q4); the window turns it into one `text` event.

**Notes.** *Why.* The window draws the text it holds with every edit not answered yet on top (D3120). A replacement is
a delete and an insert: sent as two events, the window passes through a state where the edit is half applied, and its
overlay is doubled or missing for one frame. Events before the answer (D3005) mark where a caused change ends, but a
peer's step, a release, a lost lock or a merge has no answer, so one event per operation gives no end there. The host
already makes the operations of one change together.

*Rejected:* (a) an optional `cause` on every operation, one event each: additive, but leaves both problems above, or a
rule that the client buffers caused events until the answer, which still leaves uncaused changes apart. (b) `cause`
beside `event` and `data` in the frame: changes D3005's framing for every event. (c) a flattened wrapper around the
operation: `deny_unknown_fields` cannot be kept with serde's `flatten`.

*Cost.* It changes part 3g's `text` event, a breaking change. Protocol 4 is unreleased and nobody speaks it yet, so it
stays 4.0, recorded in the changelog (D3006 as amended, coding standards §4). Second opinion (Fable), given the options
above: chose this, for the two reasons in *Why*, and asked that it be a decision with the owner's agreement rather
than called a minor version. Taiga #1053.

Agreed with the owner on 2026-12-19 (Taiga #1053).

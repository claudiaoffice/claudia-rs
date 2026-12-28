# E18.14 · Inviting with a one-time code

Taiga #1214, the second half of track A in `doc/notes/e18-14-architecture.md`. The decisions are D3208 to D3211,
agreed with the owner on 2026-12-27.

| Item | Where | What it is |
| --- | --- | --- |
| `CameIn`, `Writers` | `crates/claudia-core/src/people/came_in.rs`, `writers.rs` | Who came in and who may write, pure |
| `judge_again` | `crates/claudia-core/src/replication/replica.rs` and below | Judging steps, claims and releases again in place |
| `invitations`, `OneTimeCode` | `crates/claudia-server/src/sign_in` | What needs keys and Argon2id: making a code, coming in with one |
| `came_in`, `who_writes` | `crates/claudia-server/src/host/document_host` | Confirming, the slots, and what follows when the people change |
| `people_methods` | `crates/claudia-server/src/window` | `roster`, `add_user`, `new_code` |
| `Invitations`, `InviteDialog`, `OutScreen` | `web/app/lib/protocol-4/invitations.ts`, `web/app/components` | Mock 1, and mock 2's boards B to F |

`ShareDialog.vue` stays for protocol 3 until that is gone (#1138). `LostFileScreen` and `OutScreen` share `TextToCopyScreen`.

## Where to be careful

- *Steps of who doesn't count are in the store and the version vector*, and are passed on. Only the content leaves them out.
- *Made here is not judged:* the lock sessions make their steps without asking, as only who may type gets there (`may_type`).
- *Whose step counts is a user, so has a name.* Names of authors no longer come from presence, only from the people records.

- *Several slots can open by one name and password*, when somebody chose the same password with a new code. The one of a user counts, else
  the one of who is out (`holder_among`).

## Threat note

- *A code* is 40 random bits. Whoever has the file can try codes against its slots on a computer of their own, at about half a second and
  256 MiB each (D3192): about 17,000 years for all of them on one such computer, or 17 on a thousand. Whoever hears the code and has the file comes in as Ben, if he hasn't yet.
- *Used by a stranger first:* when Ana's device sees the stranger alone, it confirms them. Ben is then told that the code has been used, and
  to tell Ana. This is part of D3195, and the same for any code passed on by phone.
- *A changed claudia* can send steps, claims, releases or records of anybody. They count only with a signature of who may make them, or not
  at all; but steps themselves are not signed before E18.9, so it can still write under the id of a user.
- *Somebody who is out* keeps what is on their device and still gets what others write, as nothing is sealed before E18.9.
- *In memory* until claudia stops: the signing key of who is signed in. Codes are wiped once shown, and are in no log.

## Measured

`cargo run --release -p claudia-core --example judge_again`, on 2026-12-27 on a development machine under heavy load, so rather too slow:

| Steps | Characters | Taking them all in | One author out | In again |
| --- | --- | --- | --- | --- |
| 1,000 | 20,000 | 48 ms | 43 ms | 32 ms |
| 10,000 | 200,000 | 319 ms | 182 ms | 117 ms |
| 50,000 | 1,000,000 | 906 ms | 1.3 s | 924 ms |

It holds up only that document, and happens only when somebody comes to count or no longer does.

## Mutants that survive

None known. `cargo mutants` tried 536 changes in the changed lines on 2026-12-27; what it left untested has tests since, but for one in
`why_no_slot`, whose code went as it decided nothing. One of the new tests found a bug: what waits until Ben is confirmed waited until
he signed in again when he had typed nothing before. Nine changes were noticed only by the time limit, as the tests then wait for an answer
that never comes.

## Deviations from BITV

None known. The code is text that can be selected, its field and the name's say their error by `aria-describedby`, and the focus goes to the
name when it is taken. *Not checked with a screen reader.*

## Assumptions

- Ana's Share window says "someone tried the code again and didn't get in" beside Ben, as D3195 has her told. No mock shows it.
- A new code can't be made for who is a user already: that is D3262, with E18.9.
- Who may only look sees the bar "what you write is kept" when not connected, as everybody does. Its words are for another mock.

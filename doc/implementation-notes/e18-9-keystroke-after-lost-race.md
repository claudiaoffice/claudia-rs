# E18.9 · A keystroke after one's own words lost a lock race is held by the winner

Taiga #1200 (an issue found by #1064's convergence tests, `tests/e2e/devices/convergence/late-claims.spec.ts`). Ana
and Ben type at the end of the same paragraph at once. Ana's claim wins (D3062), so Ben's session ends and its result
is pending behind her claim; his window gets `named` and `waiting`. His next keystroke was already on its way, naming
his last character by its provisional id. The door resolves it to the dot it became (D3120), but that character is in
no branch's text, so the typing answered `not_found`, and the web client counted itself out of step and dropped the
keystroke.

The owner chose on 2026-12-20 that such a keystroke is refused with `locked`, held by the claim that won, as D3120
refuses the race of a claim that reached the window after the keystroke was drawn. D3120 is amended accordingly.

| Item | What it is |
| --- | --- |
| `TextTyping::refusal` (`typing/hidden.rs`) | Why a command naming characters not here is refused: held by a claim when each is in a pending step of its author's own, else not found |
| `TextTyping::refusal_beyond_session` | The same answer for the document host, before another window's edit may take the lock over |
| `sessions::refusal` (claudia-server) | Protocol 4's refusal for a `TypingFailure`, shared by both paths |

## How it works

- Every place the typing answered `NotFound` for a dot the text lacks now asks the author's view (Taiga #1117): if
  each missing character stands there and belongs to one of the author's hidden steps (`hidden_step_of`), the command
  is refused as `MakeError::Held`, behind the claim the branch reports the first one's step pending behind
  (`Pending::Hidden`, D3063). The document host turns that into `locked`, naming the claimant's opening, which the web
  client already handles: it takes the edit back and says why.
- A local number no live session holds, or a dot in no view, stays `not_found`.

## Assumptions

- Deleting one's own pending words, and naming them from another window of the device, are refused the same way: the
  task asked for "never `not_found`", and the window draws them either way.
- When the missing characters belong to steps pending behind different claims, the first named character's claim is
  given (the character the text goes after, then the ends of the deletion).

## Verified

- Host tests without processes (`claudia-server/tests/lock_sessions/lost_race.rs`) fail before the fix with
  `not_found` and pass after it; the typing tests of the lost race in `claudia-composes` now expect `Held`, and the
  convergence property no longer allows `NotFound` in a race.
- #1064's test "Two devices typing at once in the same words converge, and a character typed after the claim lost is
  refused as held" passed 6 runs in 6 without its `test.fail` mark, on #1064's branch with this one merged in
  locally. The mark is removed by whichever of the two pull requests merges second.

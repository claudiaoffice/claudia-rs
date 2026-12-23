# E18.3 · The window's marks on one device: others' carets, held words, previews, notes

**Since 2026-12-23** `DeviceTextView.vue` and `text-pieces.ts` are gone: the composes editor draws the text
(`e18-2-composes-window.md`).

Taiga #1056 (story E18.3), the half for the device's own windows, branch `e18-3-own-window-marks`. The composes window
on a `claudia` device draws, over its text, what its device tells it of the others: the held words of its other window
(`held`, D3107, #1047), that window's caret and selection (`people`, D3107), and the preview of what it types there
(`previews`, D3133, #1054). The note "You are typing here in another window" goes after a few seconds, and the notes
on pending steps from `waiting`, `released` and `other_waited` are shown. How each is drawn is D3134, undecided. The
between-devices half takes #1061 (peers' presence and previews) and #1060 (pending steps across devices).

| Item | File (`web/app/lib/protocol-4/` unless said) | What |
| --- | --- | --- |
| `PeopleState.held`, `.places`, `.previews`; `locksOf` | `people.ts` | The three sets as the device sent them last; locks refused from `after` through the held words |
| `MarkUser`, `MarkSources`, `WindowMarks`, `windowMarks` | `window-marks.ts` | Held words, previews, carets and selections, from ids to drawn places |
| `markSourcesOf` | `mark-sources.ts` | The one place that reads the marks from the state, and names who each is of |
| `Piece.held`, `.selectedBy`, `.peer`, `.preview` | `text-pieces.ts` | The paragraphs cut at the marks; a preview drawn in place of the words it replaces |
| `TextNote`, `NOTE_MS`, `noteForAWhile` | `text-note.ts` | The note next to the caret, moved out of `text-view.ts`; the held note goes after 4 s |
| `PendingSteps`, `StepNote` | `pending-steps.ts` | The feature module of the step notes |
| `caretName`, `heldByWords`, `stepNoteWords`, `lockWords` | `window-words.ts` | The words |
| `DeviceTextView.vue`, `DeviceComposesWindow.vue` | `web/app/components/device/` | The drawing, the clicks in a preview, the polite list of step notes |

## How it works

- **Sets, not events.** `held`, `people` and `previews` each carry the whole set the window is to show now; the web
  replaces what it holds, and a welcome empties all three (the device sends them again right after it when not empty).
- **Who** (D3134). An item with `own_window` (D3107) is the device's other window: "You, in another window" on its
  caret, "Held by her in another window" on its words; never decided from a name, as a peer may share it. A `user`
  null is someone on another device whose name is not known (D3130). A stopgap until #1061: a `locked` refusal without
  `held_by` is taken for the own other window, as the device leaves `held_by` out for any claimant today. Previews carry `own_window` too (D3133). The colour is the window's in the list of who is
  here.
- **Held words and refusing.** The mark covers `char_range`; `locksOf` refuses an edit from `after` through the end of
  `char_range` (D3107), so typing right after the character before the held words is refused before it is drawn, as
  the device would refuse it. Held words with no `char_range` mark nothing and refuse only typing after `after`.
- **Previews.** Drawn in place of the drawn characters of `char_range`, or right after `after` when there are none,
  with the typist's caret inside at `caret` (scalar values, turned into UTF-16, D3123). A preview whose characters the
  window does not draw is left out. A preview piece's `at` is where the words it replaces begin, and `data-at-end`
  where they end: a click in it goes to the nearer end. The window's own caret inside replaced words is drawn at the
  preview's start.
- **Carets and selections** of the other windows come from `people`: a caret right after its character (the head of the
  text is the start of the first paragraph), a selection in the zone's tint. While the other window types, its caret
  is the preview's: `people` names a caret on a provisional id by none, and one on a real id at or inside the words a
  preview of the same mark user replaces is not drawn (D3107), as `people` and `previews` share no id.
- **Peers' locks** still come as locked presence until #1061; `markSourcesOf` and `locksOf` read them beside `held`.
- **Notes.** The held note is set with `noteForAWhile` and cleared after `NOTE_MS` unless a newer note replaced it;
  the other text notes stay until the next key or click. `PendingSteps` keeps a note while a step waits and, once it is
  `released` or another's `other_waited`, one for `NOTE_MS`. It forgets them at a welcome, as a release may have come
  while the window was away. Time is an injected `sleep`, the session's own.
- **Pending words.** `PendingSteps` keeps the ranges of the last `named` (cleared by a `text` after it) and gives them
  to the step of the `waiting` that follows; the words stay marked, "Waiting for Ben's words", until `released`.
- **Looks** are composes' for colleagues in the text (`TextEditor.vue`'s zone and caret with a name), copied into
  `DeviceTextView.vue`'s styles. Held words, pending words and words in another's selection say whose they are as
  `title` and `aria-description`, not as hidden text in the text box; the name on another window's caret is hidden
  from screen readers there, and a selection has a dashed underline besides its tint (WCAG 1.4.1).

## Needs the owner's eye (no mock in `design/`)

- The own other window's caret label, "You, in another window".
- A selection drawn as the zone's tint without its underline.
- The step notes' words and their place: a plain list under the text note.
- Four seconds for the notes that go by themselves.
- The dotted underline of a pending step's words.
- The lock list under "Who is here": "You have a lock on part of the text in another window".

## Assumptions

- A device sends the typing window neither its own held words nor its own preview (D3120, D3133); if it did, the window
  would refuse typing in its own words.
- `char_range` never crosses a paragraph break (D3121); if it did, the preview would replace only the first
  paragraph's part and the rest would still be drawn.
- Two of one person's windows on one device are told apart by `user` null; a third window of the same person on
  another device is someone else until #1061.

## Tests

`web/tests/protocol-4/`, against the scripted device:

- `window-marks.test.ts`: held words, previews (UTF-16 caret, no `char_range`, the head, not drawn), carets, selections.
- `text-pieces.test.ts`: pieces cut at held words of two users, others' carets, a preview with its caret, the own caret
  inside a preview, a preview at the end, a selection.
- `mark-sources.test.ts`: who each mark is of, its colour, and the held words, carets and selections of `held`/`people`.
- `people.test.ts`: `[must not break: E18.3]` the held words and places as sets, refused from `after`; previews as a set;
  a welcome empties them.
- `text-view.test.ts`: the held note for four seconds, a newer note keeps its own time, other notes stay.
- `pending-steps.test.ts`: `[must not break: E18.3]` waiting, then released for a few seconds; `other_waited`; a release
  never heard to wait; a welcome.
- `pending-steps.test.ts` also: `[must not break: E18.3]` a pending step's words from the `named` before `waiting`
  until `released`; none after a `text` between them; a welcome.
- `device-text-view.test.ts`: `[must not break: E18.3]` the component rendered as markup in Node: the preview in place
  of the held words with its `data-preview-*` and "Held by her in another window", the caret's name hidden from
  readers; a click into the preview through the rendered attributes (`clickedPlace`); pending words and the polite
  list of step notes; a selection said as "Selected by Ben".
- `device-composes-session.test.ts`, `window-words.test.ts`.

## Dependencies

- `@vitejs/plugin-vue` 6.0.10, a dev dependency of `web/`. *Why:* vitest compiles `.vue` files with it, so the
  component test renders `DeviceTextView.vue` to markup with `vue/server-renderer` in Node (no DOM is mounted, as
  `vitest.config.ts` keeps it). *Alternative:* `@vue/test-utils` with `happy-dom` or `jsdom`, two new packages and a DOM
  the project's tests have kept out; or no component test, which the review refused. *Maintained:* it is Vue's own
  plugin for Vite, released by the Vue team, and Nuxt already installs this very version (the lock file had it), so
  it adds no new code to the install. *Licence:* MIT, which fits the GPL-3.0 of claudia's web UI; it is used in tests
  only and is not shipped in the build.

## Use before delivery (2026-12-20, this branch with #1047's and #1054's host merged, at 8abb432a)

`claudia --data <new folder> --port 18765 --author-name Ana --web web/.output/public`, a Playwright script with two
pages, keys pressed one by one, in **Chromium** and in **Firefox**, the same in both:

- The first window created a document and typed "The quick brown fox jumps"; past the idle time the second showed it.
- The first moved its caret back and typed " red": the second showed "The quick brown red fox jumps" at once, as a
  preview, marked "Held by her in another window", with the caret "You, in another window" after "red"; the first
  showed no mark.
- "x" typed in the held words of the second did not appear in either window; the second said "You are typing here in
  another window", and the note was gone four seconds later.
- Past the idle time the marks went in the second; each window showed the other's caret, and closing the first took
  its caret away from the second. No console errors (but the protocol 3 start page's `/api/presence`).

## What could not be run

- `waiting`, `released` and `other_waited` on a device: between two windows of one device no step waits; they are
  tested on the scripted device only, for #1060.
- Selections on a device: the windows sent none in the check (the keyboard selection of the text view was not used).

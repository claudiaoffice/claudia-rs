# E18.3 · The web's text view on protocol 4

Taiga #1055 (story E18.3), branch `e18-3-text-view`. The composes window on a `claudia` device shows its text and
types in it, on protocol 4: the visible text as paragraphs of text chunks with character ids, the queue of edits not
answered yet drawn at once (D3120), one `replace_text` on its way at a time, `named` renaming provisional ids in place,
and the caret and the selection held on ids. It is built as new modules beside #1048's in `web/app/lib/protocol-4/`, on
the generated protocol 4 types; protocol 3's `paragraphs.ts` and `text-session.ts` are not used or changed.

| Item                                                                | File                                    | What                                                                                     |
| ------------------------------------------------------------------- | --------------------------------------- | ---------------------------------------------------------------------------------------- |
| `scalarsOf`, `scalarCount`, `scalarsBeforeUnit`, `unitsBeforeScalar`, `graphemeBefore`, `graphemeAfter` | `text-units.ts` | UTF-16 ↔ Unicode scalar values (D3123), caret steps by grapheme |
| `WindowParagraph`, `WindowCharacter`, `applyOperations`, `renamed`, `OutOfStep` | `window-text.ts`  | The window text; protocol 4's `text` operations applied together (D3127); `named` (D3120) |
| `UnansweredEdit`, `UnansweredCharacter`, `WindowAnchor`, `drawnCharacters`, `drawnParagraphs`, `Unplaceable` | `drawn-text.ts` | The drawn text: the window text with the queue on top |
| `typing`, `enter`, `backspace`, `deleteForward`, `caretStep`, `mergedInto`, `touchesLock` | `text-edits.ts` | What each key does, as an edit (D3121, D3122); joining to the last unsent edit; refusing where held |
| `placeAfterChange`, `removeAfterChange`, `answeredIds`, `withAnswered`, `editWithPlaces` | `edit-places.ts` | Places kept right after others' deletes (D3131) and after an answer (D3132) |
| `TextView`, `TextViewState`, `TextNote`                             | `text-view.ts`                          | The feature module: queue, wire, held events, refusals, reloading (D3117, D3120, D3132)   |
| `paragraphPieces`                                                   | `text-pieces.ts`                        | The pieces a paragraph is drawn in, with where each starts, for clicks                   |
| `textNoteWords`                                                     | `window-words.ts`                       | The note next to the caret, in the scenarios' words                                      |
| `DeviceTextView.vue`                                                | `web/app/components/device/`            | The editor: keys, clicks, paste, caret and selection drawn                                |

`DeviceComposesSession` now builds the text view beside people and other devices (`session.text`), and its state
carries `TextViewState`. `DeviceComposesWindow.vue` shows `DeviceTextView` above "Who is here".

## How it works

- **Loading.** The welcome carries no text, so after every welcome the view asks `paragraphs`. A `text` event that
  comes while it is on its way is dropped, but the view asks again, up to three times, since on #1042's device the
  answer's version is read in a second turn and an event sent in between would be on top of the answer (D3132, Fable's
  finding). `named` while loading renames only the caret and the selection, so they are found in the answer, which has
  real ids only; a place not found falls back to where it was drawn.
- **Keys** (`text-edits.ts`). Typing replaces the selection or goes after the caret; Enter puts a break after the caret,
  and at a paragraph's start before the paragraph's break, at the head for the first (`after: null`), keeping the
  caret, with a `look` once answered (Q8); Backspace takes the grapheme before the caret, at a paragraph's start its
  break, nothing at the start of the first paragraph (D3073); Delete the grapheme after, or the next break. A selection
  across a break, deleted or typed over, is one edit (D3121). Text with line breaks (pasted) is split into text and
  breaks.
- **The queue** (D3120). Each edit is drawn at once and queued. Typing at the end of the last edit not sent yet is
  joined to it, Backspace over its end trims it, typing where a removal removed joins it; a break is never joined to
  text, and no edit carries more than the welcome's `limits.max_text`. A place on a character typed in an edit not
  answered yet is an unanswered character, never a guessed id.
- **Answers, not events** (D3132). While an edit is on its way, `text` and `named` events wait; with the answer they
  are applied in order, then the edit leaves the queue, in one step. The answer's `cursor`, renamed through any `named`
  among them, is the last character the edit put in; the characters before it are checked against what was typed, and
  the places on the edit's unanswered characters take their ids. `cause` is never read.
- **Others' changes.** A place on a character someone else deleted moves to the nearest one before it that stays, once
  per `text` event (D3131). Since places are ids, the caret stays by its character when others type above it, with no
  code for it.
- **Refusals.** An edit that removes a held character, or puts text after one, is refused before it is drawn, and the
  note says who holds it ("You are typing here in another window" when it is this device's author). The locks are
  #1048's `locksOf`; a lock whose ends the window does not draw refuses nothing. A `locked` answer takes the edit back,
  with the edits behind it at that place: those naming its characters, going where it went, or into what it removed
  (D3120, Fable). `not_found` and any other refusal mean the window's ids are wrong: it asks for the text again and
  says so; after three reloads in a row it stops and says to reload the page.
- **A lost socket** drops every edit not answered, since whether the device took it is unknown; typing is refused until
  the window is open again, and the next welcome loads the text.
- **Telling where the caret is.** After a caret move by arrow or click, once nothing is on its way, `look { at }`, then
  `presence` with the selection when there is one, or `[]` when there was one.

## Assumptions

- A new document's text has a first paragraph (checked on the device: it does). A text with no paragraph is drawn
  empty and refuses typing.
- The device never sends a window its own lock in presence (D3120: the typing window sees no mark of its own lock). If
  it did, the window would refuse typing in its own words.
- `languages` operations are ignored: the cut shows no languages of words. `move` and `style` are applied.

## Open questions (for the coordinator and the owner)

- **D3131** departs from D3123's wording ("nothing is rewritten") for the window's own places; undecided, for the owner.
- **D3132** is undecided; its last paragraph asks #1042's module to read the text and the version in one turn.
- **#1047:** does presence's lock range include the character before the session stretch (D3068)? If not, typing right
  after it is drawn and then refused with `locked`, which takes it back (a flicker, not a loss).

## BITV deviations

- The text box is a `div` with `role="textbox"` and `aria-multiline`, not an editable element: a screen reader is not
  told the caret's place or the characters typed as it reads them. The caret is drawn, `aria-hidden`.
- Text that comes without key events (an input method, dictation, the on-screen keyboard's suggestions) is not taken:
  only key presses and paste. The spike left composition out too.
- Home, End, ↑, ↓, word steps and the keyboard selection beyond ←/→ with Shift are not there.

## For the tasks after this one

- **#1056** draws others' carets, held words and previews into `DeviceTextView` (`paragraphPieces` gives each piece's
  place), and decides how the text note looks and how long it stays; today it stays until the next key or click.
- **#1057** can drive the window by key presses; the browser tool's "type" inserts text without key events and is not
  taken (see BITV).

## Tests

`web/tests/protocol-4/`, against the scripted device (`scripted-device.ts`):

- `text-units.test.ts`: an emoji is one character; offsets inside a surrogate pair; grapheme steps.
- `window-text.test.ts`: inserts, chunk splits, breaks at the head, deletes joining paragraphs, move and style; out of
  step for a character not held or one before the first break; a failing operation leaves the text as it was; `named`
  across entries, other series, an unnamed character.
- `drawn-text.test.ts`: the queue drawn in order, removals, breaks, an edit that lost its place.
- `text-edits.test.ts`: each key's edit, Enter at a start (`look`), Backspace at the first start, whole graphemes,
  caret steps, joining and trimming, refusing where held and not where it cannot tell.
- `edit-places.test.ts`: places after others' deletes, removals shrunk or dropped, the walk back from the cursor and its
  check.
- `text-view.test.ts`: loading; `[must not break: E18.3]` typing drawn at once, one request on its way, the next naming
  the id the answer gave, the event of an edit kept until its answer; the cursor renamed by a `named` before the answer;
  the caret by its character when others type above; Backspace on unsent typing; Enter, and Enter at a start with its
  `look`; refused before drawing; `locked` taking back; `not_found` and a mismatched answer reloading; text events while
  loading; a lost socket; selection typed over; `look` and `presence`; giving up after three reloads.
- `text-pieces.test.ts`, `window-words.test.ts`.

## Use before delivery (2026-12-19, against #1042's `e18-2-window` at 7163523b, built in its own worktree)

`claudia --data <folder> --port 8765 --web web/.output/public --author-name Ana`, this branch's web build, the built-in
browser (Chromium), the Open dialog with `?app=composes`, keys pressed one by one:

- A new document shows one empty paragraph with the caret. "hello world" typed shows at once; the device kept exactly
  that (the document opened again in a new page).
- Enter in the middle splits the paragraph, the caret at the start of the second; Enter at that start puts an empty
  paragraph above and keeps the caret; Backspace there joins the empty one, Backspace again joins "hell" and "o world",
  the caret after "hell" each time; Delete at a paragraph's end joins the next one; a selection across a break typed
  over is replaced by the letter; "teh", Backspace twice, "he" reads "the".
- Typing, waiting past the idle time, typing on: no letter doubled or lost, the caret in place.
- A click inside a word puts the caret between the right letters.
- A second window on the document typed "ab" at the start; after its idle release the first window showed it, and its
  caret stayed after the same letters.
- The device stopped and started again: the window came back by itself with the text and the caret where they were,
  and typing went on.
- No warning in the device's log; the page's console showed only the protocol 3 start page's failed `/api/presence`.

## What could not be run

- Refusing before drawing and `locked` on a real device: the device sends no lock in presence yet (#1047); tested on
  the scripted device only.
- A session hand-over at the longest time during continuous typing, and a `named` between an event and its answer, on
  the device: tested on the scripted device only (the spike ran the hand-over).
- Firefox: only Chromium was run.

## Bugs found

- In this work, fixed before commit: renaming made a copy of the edit on its way, so its answer did not take it out of
  the queue and it was sent again (found by the test of a `named` before the answer).

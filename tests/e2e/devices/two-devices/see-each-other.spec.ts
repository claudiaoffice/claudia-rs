// Two-device scenarios, rule "Ana and Ben see each other and type at the same time"
// (doc/specs/p2p-cut/two-devices.feature, Taiga #1065): two real devices connected to each other, Ana's window on hers
// and Ben's on his, keys pressed one by one.
import { IDLE_SECONDS, POLL, SHOW_MS, type ComposesWindow } from '../harness/composes-window.js'
import { FAR_AWAY, WITHIN_A_SECOND, bothKeep, drawWithin, expect, test } from '../harness/two-devices.js'

const RED_FOX = 'The quick brown red fox jumps over the lazy dog'
/** What Ben's window says next to his caret when a letter he types is refused in the words Ana holds. */
const ANA_TYPING = 'Ana is typing here'
/** How long the note next to the caret may stay: "a few seconds". */
const NOTE_MS = 10_000

/** Ana has just typed " red" after "brown", every letter has reached her device, and Ben's window marks the words she
 *  holds there, as held by her: the idle time has not passed yet. */
async function anaTypesRed(anaWindow: ComposesWindow, benWindow: ComposesWindow): Promise<void> {
  await anaWindow.caretAfter('brown')
  await anaWindow.type(' red')
  await anaWindow.settle()
  await expect
    .poll(() => benWindow.marksHeldAround('brown red', 'Held by Ana'), { message: "Ben's window marks Ana's words", timeout: SHOW_MS, intervals: POLL })
    .toBe(true)
}

// Waits for presence and previews between devices (Taiga #1061): once it is on main, this is `test`.
test.fixme('Ana and Ben type in different paragraphs at once, and the text is the same on both', async ({ two }) => {
  const { anaWindow, benWindow } = two
  await anaWindow.caretAfter('brown')
  await benWindow.caretAfter('away')
  await Promise.all([anaWindow.type(' red'), benWindow.type('!')])
  const typed = [RED_FOX, `${FAR_AWAY}!`]
  await drawWithin([anaWindow, benWindow], typed, WITHIN_A_SECOND)
  await bothKeep(two, typed)
})

// Waits for presence and previews between devices (Taiga #1061): once it is on main, this is `test`.
test.fixme('Ben sees Ana\'s caret with her name, even when she does not type', async ({ two: { anaWindow, benWindow } }) => {
  await anaWindow.caretAfter('lazy')
  await expect
    .poll(() => benWindow.showsCaretAfter('Ana', 'lazy'), { message: "Ben's window draws Ana's caret after \"lazy\"", timeout: WITHIN_A_SECOND, intervals: POLL })
    .toBe(true)
})

// Waits for presence and previews between devices (Taiga #1061): once it is on main, this is `test`.
test.fixme('Ben sees the words Ana holds, and her typing as she types', async ({ two: { anaWindow, benWindow } }) => {
  await anaWindow.caretAfter('brown')
  await anaWindow.type(' red')
  const typed = Date.now()
  await expect
    .poll(() => benWindow.marksHeldAround('brown red', 'Held by Ana'), { message: "Ben's window marks Ana's words", timeout: WITHIN_A_SECOND, intervals: POLL })
    .toBe(true)
  // Shown while her lock holds, so before the idle time has passed.
  await drawWithin([benWindow], [RED_FOX, FAR_AWAY], IDLE_SECONDS * 1000 - (Date.now() - typed))
})

// Waits for locks between devices (Taiga #1060) and the holder's name (#1061): once it is on main, this is `test`.
test.fixme('A letter Ben types inside the words Ana holds never appears, and his window says why', async ({ two }) => {
  const { anaWindow, benWindow } = two
  // Put there before Ana holds the words: a window draws its caret inside someone's preview at the preview's start,
  // so the arrow keys cannot find the place there.
  await benWindow.caretAfter('quick')
  await anaTypesRed(anaWindow, benWindow)
  await benWindow.type('x')
  await expect.poll(() => benWindow.note(), { message: "Ben's note", timeout: SHOW_MS, intervals: POLL }).toBe(ANA_TYPING)
  for (const window of [anaWindow, benWindow]) expect(await window.paragraphs(), `${window.name} draws`).toEqual([RED_FOX, FAR_AWAY])
  await expect.poll(() => benWindow.note(), { message: "Ben's note goes after a few seconds", timeout: NOTE_MS, intervals: POLL }).toBe('')
  await bothKeep(two, [RED_FOX, FAR_AWAY])
  for (const window of [anaWindow, benWindow]) expect(await window.paragraphs(), `${window.name} draws`).toEqual([RED_FOX, FAR_AWAY])
})

// Waits for presence and previews between devices (Taiga #1061): once it is on main, this is `test`.
test.fixme('After Ana pauses longer than the idle time, Ben may type there', async ({ two }) => {
  const { anaWindow, benWindow } = two
  await anaTypesRed(anaWindow, benWindow)
  await bothKeep(two, [RED_FOX, FAR_AWAY])
  await expect.poll(() => benWindow.marksHeld(), { message: "Ben's window marks", timeout: SHOW_MS, intervals: POLL }).toBe(false)
  await benWindow.caretAfter('quick')
  await benWindow.type('x')
  const quickx = ['The quickx brown red fox jumps over the lazy dog', FAR_AWAY]
  await drawWithin([anaWindow, benWindow], quickx, WITHIN_A_SECOND)
  await bothKeep(two, quickx)
})


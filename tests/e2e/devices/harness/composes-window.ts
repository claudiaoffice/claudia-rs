// The composes window of the web build on a real `claudia` device, driven as a person drives it (Taiga #1057): opened
// or created through the start page, keys pressed one by one, the caret moved with the arrow keys, and what the window
// draws read back: its paragraphs, its caret, the words it marks as held and the note next to its caret.
//
// It reads the window by the `data-*` attributes of `TextEditor.vue` and the frame around it, never by its looks, but
// for the class that marks held words. Its own caret is the browser's: the text is editable, and every key is pressed.
import type { Locator, WebSocket } from '@playwright/test'
import { expect } from '@playwright/test'
import { webBuild, type HarnessDevice, type HarnessDevices } from './devices.js'
import type { HarnessWindow } from './fixtures.js'
import { fillInDocumentForm, fillInUser } from './signing-in.js'

/** The scenarios' lock settings (one-device.feature's background): 3 words on each side of the caret, released after
 *  2 seconds without typing, handed over after at most 10 seconds. */
export const IDLE_SECONDS = 2
export const LONGEST_SECONDS = 10
const SCENARIO_SETTINGS = `format = 1\n[locks]\nidle = ${String(IDLE_SECONDS)}\nlongest = ${String(LONGEST_SECONDS)}\nradius = 3\n`
/** How long a window or the device may take to show what a test waits for, when no lock time is involved. */
export const SHOW_MS = 10_000
/** How long a window may take to open its document. No scenario measures it, and it holds what is slow once: a browser that has
 *  just started loads the page for the first time, which takes a cold Windows runner over 10 seconds, and signing in is slow on
 *  purpose: up to 20 seconds with a one-time code on a computer that builds beside the tests (D3192). */
const OPENS_MS = 60_000
/** How often a test reads a window or the device again while it waits: often enough that a time it measures is not
 *  the poll's back-off. */
export const POLL = [50]
/** How long a test waits for the idle time to pass and the device to make the session's step. */
export const IDLE_PASSED_MS = IDLE_SECONDS * 1000 + SHOW_MS
/** The note a window shows below its text when a letter is refused in words its other window holds. */
export const TYPING_ELSEWHERE = 'You are typing here in another window'
/** What a window says of words the device's other window holds (D3134). */
export const HELD_IN_ANOTHER_WINDOW = 'Held by her in another window'
/** The paragraph break (D3045), which starts every paragraph of a text. */
const PARAGRAPH_BREAK = '\u2029'
/** How many reads in a row, 25 ms apart, must find no request of a window waiting before it counts as settled. */
const QUIET_READS = 4

/** The next device, Ana's first, with the scenarios' lock settings, serving the web build, not started. */
export function makeScenarioDevice(devices: HarnessDevices): HarnessDevice {
  const device = devices.make()
  device.writeSettings(SCENARIO_SETTINGS)
  device.web = webBuild()
  return device
}

/** Ana's device with the scenarios' lock settings, serving the web build, started. */
export async function startScenarioDevice(devices: HarnessDevices): Promise<HarnessDevice> {
  const ana = makeScenarioDevice(devices)
  await ana.start()
  return ana
}

/** The paragraphs of `doc` as the device keeps them on main: what was typed once its lock session ended. */
export async function keptParagraphs(device: HarnessDevice, doc: string): Promise<string[]> {
  const { texts } = (await device.fingerprint(doc)).main
  if (texts.length > 1) throw new Error(`more than one text: ${JSON.stringify(texts)}`)
  return texts.map((each) => each.text).join('').split(PARAGRAPH_BREAK).slice(1)
}

/** Every one of `windows` draws `paragraphs`, and the device keeps them: once the idle time has passed, as a lock
 *  session's step is made when it ends (D3120). */
export async function textReads(device: HarnessDevice, windows: ComposesWindow[], paragraphs: string[]): Promise<void> {
  for (const window of windows) {
    await expect.poll(() => window.paragraphs(), { message: `${window.name} draws`, timeout: SHOW_MS, intervals: POLL }).toEqual(paragraphs)
  }
  const doc = windows[0]?.doc ?? ''
  await expect.poll(() => keptParagraphs(device, doc), { message: 'the device keeps', timeout: IDLE_PASSED_MS, intervals: POLL }).toEqual(paragraphs)
}

/** Ana's first window on a new composes document "cut", and her second window on it. */
export async function openTwoWindows(
  device: HarnessDevice,
  openWindow: (device: HarnessDevice) => Promise<HarnessWindow>,
): Promise<[ComposesWindow, ComposesWindow]> {
  const first = await ComposesWindow.create(await openWindow(device), 'cut', 'her first window')
  const second = await ComposesWindow.open(await openWindow(device), first.doc, 'her second window')
  return [first, second]
}

/** The requests a page sends over its document's window sockets, and which the device has answered, per socket; and
 *  the requests a socket closed with no answer, which were lost. */
class AnsweredRequests {
  /** Each open socket's requests that wait, by id: what was sent. */
  private readonly unanswered = new Map<WebSocket, Map<unknown, string>>()
  readonly lost: string[] = []

  constructor(window: HarnessWindow) {
    window.page.on('websocket', (socket) => {
      if (!socket.url().endsWith('/ws')) return
      const waiting = new Map<unknown, string>()
      this.unanswered.set(socket, waiting)
      socket.on('framesent', ({ payload }) => {
        const request = JSON.parse(String(payload)) as { id?: unknown }
        if ('id' in request) waiting.set(request.id, String(payload))
      })
      socket.on('framereceived', ({ payload }) => {
        const answer = JSON.parse(String(payload)) as { id?: unknown; ok?: unknown }
        if ('ok' in answer) waiting.delete(answer.id)
      })
      socket.on('close', () => {
        this.lost.push(...waiting.values())
        this.unanswered.delete(socket)
      })
    })
  }

  /** The requests of the open sockets that wait for their answer. */
  waiting(): string[] {
    return [...this.unanswered.values()].flatMap((waiting) => [...waiting.values()])
  }
}

/** One composes window on a device, with its document open. */
export class ComposesWindow {
  private constructor(
    readonly window: HarnessWindow,
    private readonly requests: AnsweredRequests,
    readonly doc: string,
    /** The window, as a failing test names it. */
    readonly name: string,
  ) {}

  /** Creates a composes document through the start page, as `name` asks, and returns its window. The document is
   *  called `name` (D3097); its id is its creating step's (D3074). */
  static async create(window: HarnessWindow, name: string, label = 'her window'): Promise<ComposesWindow> {
    const requests = new AnsweredRequests(window)
    await window.page.goto(`${window.device.url}/?app=composes`)
    await fillInDocumentForm(window.page, name, window.device.author)
    await window.page.getByRole('button', { name: 'Create document' }).click()
    await waitForText(window)
    return new ComposesWindow(window, requests, await shownDocument(window), label)
  }

  /** Opens the document `doc` through the start page and returns its window. */
  static async open(window: HarnessWindow, doc: string, label = 'her window'): Promise<ComposesWindow> {
    const opened = new ComposesWindow(window, new AnsweredRequests(window), doc, label)
    await opened.openAgain()
    return opened
  }

  /** The window on the document that `opens` leads to, as the import dialog does. */
  static async openedBy(window: HarnessWindow, opens: () => Promise<void>, label = 'her window'): Promise<ComposesWindow> {
    const requests = new AnsweredRequests(window)
    await opens()
    await waitForText(window)
    return new ComposesWindow(window, requests, await shownDocument(window), label)
  }

  /** Reloads the page, as a person reloads the window, and opens the document again from the start page. */
  async reopen(): Promise<void> {
    await this.window.page.reload()
    await this.openAgain()
  }

  private async openAgain(): Promise<void> {
    await this.window.page.goto(`${this.window.device.url}/?app=composes&doc=${this.doc}`)
    await fillInUser(this.window.page, this.window.device.author)
    await this.window.page.getByRole('button', { name: 'Open', exact: true }).click()
    await waitForText(this.window)
  }

  /** Closes the window, as a person closes its tab. */
  async close(): Promise<void> {
    await this.window.page.close()
  }

  /** Waits until the device has answered every request the window sent, as it has a moment after a person stops
   *  typing: a key press is drawn at once, but sent only once the edit before it is answered (D3120). The next edit
   *  goes out a moment after the answer before it comes, so no request may wait on several reads in a row. Fails when
   *  a socket closed with requests unanswered. */
  async settle(): Promise<void> {
    let quiet = 0
    await expect
      .poll(
        async () => {
          await this.window.page.waitForTimeout(25)
          const waiting = this.requests.waiting()
          quiet = waiting.length === 0 ? quiet + 1 : 0
          // What waits is in the failure's message.
          return quiet >= QUIET_READS ? 'all answered' : waiting
        },
        { message: `${this.name}'s requests answered`, timeout: SHOW_MS, intervals: [0] },
      )
      .toBe('all answered')
    expect(this.requests.lost, `${this.name}'s socket closed before the device answered`).toEqual([])
  }

  /** Presses the key of each letter of `text`, one after the other. */
  async type(text: string): Promise<void> {
    for (const letter of text) await this.window.page.keyboard.press(letter)
  }

  /** Presses `key` (`Enter`, `Backspace`, `Delete`, `ArrowLeft` …) `times` times. */
  async press(key: string, times = 1): Promise<void> {
    for (let k = 0; k < times; k++) await this.window.page.keyboard.press(key)
  }

  /** Deletes the word before the caret with the keys of the system the browser runs on: a Mac's are Option+Backspace. */
  async deleteWord(): Promise<void> {
    await this.press(process.platform === 'darwin' ? 'Alt+Backspace' : 'Control+Backspace')
  }

  /** Types `paragraphs` into an empty text, with Enter between them, and waits until the device has them all. */
  async write(...paragraphs: string[]): Promise<void> {
    for (const [k, paragraph] of paragraphs.entries()) {
      if (k) await this.press('Enter')
      await this.type(paragraph)
    }
    await this.settle()
  }

  /** The paragraphs the window draws now, each as its text, without carets and their names. */
  async paragraphs(): Promise<string[]> {
    return (await this.drawn()).map((pieces) => pieces.map((piece) => piece.text).join(''))
  }

  /** What the window draws, paragraph by paragraph: pieces of text, a preview's too but not the words it stands in
   *  place of, with what a mark says of their holder; and other people's carets, with the name on each. */
  private drawn(): Promise<{ text: string; held?: string; caretOf?: string }[][]> {
    return this.box().evaluate((box) =>
      [...box.querySelectorAll('[data-paragraph]')].map((p) =>
        [...p.querySelectorAll<HTMLElement>('[data-seg]:not([hidden]), [data-before], .peer-caret')].map((piece) => {
          if (piece.matches('.peer-caret')) return { text: '', caretOf: piece.querySelector('b')?.textContent ?? '' }
          const held = piece.closest<HTMLElement>('.theirs-held')?.title
          return { text: piece.textContent, ...(held === undefined ? {} : { held }) }
        }),
      ),
    )
  }

  /** Where the window's own caret is, the browser's: its paragraph and the characters drawn before it there. */
  caret(): Promise<[number, number] | null> {
    return this.box().evaluate((box): [number, number] | null => {
      const { focusNode, focusOffset } = document.getSelection() ?? { focusNode: null, focusOffset: 0 }
      const index = [...box.querySelectorAll('[data-paragraph]')].findIndex((p) => p.contains(focusNode))
      const paragraph = box.querySelectorAll('[data-paragraph]')[index]
      if (!focusNode || !paragraph) return null
      const range = document.createRange()
      range.selectNodeContents(paragraph)
      range.setEnd(focusNode, focusOffset)
      const before = [...range.cloneContents().querySelectorAll('[data-seg]:not([hidden]), [data-before]')]
      return [index, before.reduce((sum, piece) => sum + piece.textContent.length, 0)]
    })
  }

  /** The words the window marks as held, each paragraph's held pieces joined, with what the marks say of the holder. */
  async held(): Promise<{ text: string; says: string[] }[]> {
    return (await this.drawn()).map((pieces) => {
      const held = pieces.filter((piece) => piece.held !== undefined)
      return { text: held.map((piece) => piece.text).join(''), says: [...new Set(held.map((piece) => piece.held ?? ''))] }
    })
  }

  /** Whether the window marks words around `words` as held, by Ana in another window unless `holder` says by whom
   *  (`Held by Ana`), and nothing else there. */
  async marksHeldAround(words: string, holder = HELD_IN_ANOTHER_WINDOW): Promise<boolean> {
    return (await this.held()).some(({ text, says }) => text.includes(words) && says.length === 1 && says[0] === holder)
  }

  /** The carets of other people the window draws, each with the name on it and its place: its paragraph and the
   *  characters before it there. */
  async peerCarets(): Promise<{ name: string; place: [number, number] }[]> {
    return (await this.drawn()).flatMap((pieces, index) =>
      pieces.flatMap((piece, k): { name: string; place: [number, number] }[] => {
        if (piece.caretOf === undefined) return []
        return [{ name: piece.caretOf, place: [index, pieces.slice(0, k).reduce((sum, { text }) => sum + text.length, 0)] }]
      }),
    )
  }

  /** Whether the window draws `name`'s caret right after `words`, which stand once in the text. */
  async showsCaretAfter(name: string, words: string): Promise<boolean> {
    const [paragraph, at] = await this.placeOf(words)
    return (await this.peerCarets()).some((caret) => caret.name === name && caret.place[0] === paragraph && caret.place[1] === at + words.length)
  }

  /** The lines of the history in History & Chat, oldest first, as a person reads them. */
  async history(): Promise<{ who: string; what: string; time: string }[]> {
    return this.window.page.locator('[data-row^="c:"]').evaluateAll((rows) =>
      rows.map((row) => {
        const read = (part: string) => (row.querySelector(part)?.textContent ?? '').trim()
        return { who: read('.who'), what: read('.what'), time: read('time') }
      }),
    )
  }

  /** What the lines of the history say was done, oldest first, but the first: that the document was created. */
  async done(): Promise<string[]> {
    const [first, ...others] = (await this.history()).map(({ what }) => what)
    if (first !== undefined && first !== 'created the document') throw new Error(`the first line says ${first}`)
    return others
  }

  /** The bar across the window, as while the device is apart or the window lost its device; empty when there is none. */
  async bar(): Promise<string> {
    // Read in one step: a bar counted and then read may be gone in between, and the read would wait for it.
    const [text] = await this.window.page.getByTestId('window-bar').allInnerTexts()
    return (text ?? '').trim()
  }

  /** What the connection indicator says. */
  async indicator(): Promise<string> {
    return (await this.window.page.getByTestId('link-words').innerText()).trim()
  }

  /** The notes that someone else also wrote while the devices were apart. */
  alsoWrote(): Promise<string[]> {
    return this.window.page.getByTestId('also-wrote').allInnerTexts()
  }

  /** Whether the window marks any words as held. */
  async marksHeld(): Promise<boolean> {
    return (await this.held()).some(({ text }) => text !== '')
  }

  /** The note the window shows below the text, empty when there is none. */
  async note(): Promise<string> {
    return (await this.window.page.getByTestId('text-note').innerText()).trim()
  }

  /** Moves the caret right after `words`, which stand once in the text, with the arrow keys. */
  async caretAfter(words: string): Promise<void> {
    const [paragraph, at] = await this.placeOf(words)
    await this.moveCaretTo([paragraph, at + words.length])
  }

  /** Moves the caret right before `words`, which stand once in the text, with the arrow keys. */
  async caretAtStartOf(words: string): Promise<void> {
    await this.moveCaretTo(await this.placeOf(words))
  }

  /** Selects from the start of `startOf` to the end of `endOf`, each once in the text, with Shift and the arrow keys. */
  async select(startOf: string, endOf: string): Promise<void> {
    const start = await this.placeOf(startOf)
    const [endParagraph, endAt] = await this.placeOf(endOf)
    const end: [number, number] = [endParagraph, endAt + endOf.length]
    await this.moveCaretTo(start)
    const paragraphs = await this.paragraphs()
    // Each paragraph break between the two ends is one step of the caret.
    const between = paragraphs.slice(start[0], end[0]).reduce((sum, p) => sum + p.length + 1, 0)
    await this.press('Shift+ArrowRight', between - start[1] + end[1])
    expect(await this.caret(), 'where the selection ends').toEqual(end)
  }

  private async placeOf(words: string): Promise<[number, number]> {
    const paragraphs = await this.paragraphs()
    const places = paragraphs.flatMap((p, k) => (p.includes(words) ? [[k, p.indexOf(words)] as [number, number]] : []))
    const [place] = places
    if (places.length !== 1 || !place || paragraphs[place[0]]?.split(words).length !== 2) {
      throw new Error(`${JSON.stringify(words)} not once in ${JSON.stringify(paragraphs)}`)
    }
    return place
  }

  private async moveCaretTo(place: [number, number]): Promise<void> {
    const steps = (await this.paragraphs()).reduce((sum, p) => sum + p.length + 1, 0)
    for (let step = 0; step <= steps; step++) {
      const caret = await this.caret()
      if (!caret) throw new Error(`${this.name} draws no caret`)
      if (caret[0] === place[0] && caret[1] === place[1]) return
      const right = caret[0] < place[0] || (caret[0] === place[0] && caret[1] < place[1])
      await this.press(right ? 'ArrowRight' : 'ArrowLeft')
    }
    throw new Error(`the caret did not reach ${JSON.stringify(place)}: it is at ${JSON.stringify(await this.caret())}`)
  }

  private box(): Locator {
    return this.window.page.getByTestId('text')
  }
}

/** The id of the document `window` shows, which its title does not say (D3097). */
export async function shownDocument(window: HarnessWindow): Promise<string> {
  const id = await window.page.locator('h1[data-document]').getAttribute('data-document')
  if (!id) throw new Error('the window shows no document')
  return id
}

/** Waits until the window has opened its document and loaded its text. */
export async function waitForText(window: HarnessWindow): Promise<void> {
  await window.page.waitForSelector('[data-testid=text][aria-busy=false]', { timeout: OPENS_MS })
}
